use krub_icons::text_pane::Part;

use super::galleries::{cref_param, shapes_gallery};
use super::{
    Color32, CornerRadius, Icon, Rect, Sense, SlideApp, Stroke, Tokens, Ui, Value, big, big_button, big_button_ex, color_split, dropdown, enabled,
    fmt_state, group, icon_toggle, json, pos2, rows, run, scheme, small, small_button, small_button_ex, small_button_named, toggle, vec2, widgets,
};
use crate::theme;

// ---------- Home ----------

fn clipboard_group(app: &mut SlideApp, ui: &mut Ui) {
    group(ui, |ui| {
        let (main, arrow) = crate::widgets::own_tip(|| big_button_ex(ui, Icon::Paste, tl!("Paste"), enabled(app, "edit.paste"), true, false));
        if main.on_hover_text(tl!("Paste (⌘V)")).clicked() {
            run(app, "edit.paste", json!({}));
        }
        if let Some(a) = arrow {
            egui::Popup::menu(&a).show(|ui| {
                if widgets::icon_menu_item(ui, Icon::Paste, tl!("Paste"), true).clicked() {
                    run(app, "edit.paste", json!({}));
                }
                if widgets::icon_menu_item(ui, Icon::ClearFormatting, tl!("Paste and Match Formatting"), true).clicked() {
                    run(app, "edit.pasteText", json!({}));
                }
                if widgets::icon_menu_item(ui, Icon::Object, tl!("Paste Special…"), true).clicked() {
                    run(app, "app.pasteSpecial", json!({}));
                }
                if widgets::icon_menu_item(ui, Icon::FormatPainter, tl!("Paste Formatting"), true).clicked() {
                    run(app, "format.painterApply", json!({}));
                }
            });
        }
        rows(ui, |ui| {
            ui.horizontal(|ui| {
                small(app, ui, Icon::Cut, tl!("Cut"), "edit.cut", json!({}));
                small(app, ui, Icon::Copy, tl!("Copy"), "edit.copy", json!({}));
            });
            crate::ribbon_layout::row_gap(ui);
            ui.horizontal(|ui| {
                let on = app.session.painter.is_some();
                let en = enabled(app, "format.painter");
                let r = crate::widgets::own_tip(|| small_button(ui, Icon::FormatPainter, tl!("Format"), en, on))
                    .on_hover_text(tl!("Format Painter (double-click to keep it on)"));
                if r.double_clicked() {
                    run(app, "format.painter", json!({"sticky": true}));
                } else if r.clicked() {
                    if on {
                        app.session.painter = None;
                    } else {
                        run(app, "format.painter", json!({}));
                    }
                }
            });
        });
    });
}

/// Paints layout `li` of the first master in the middle of `r`, in the slide's shape, and returns
/// where.
pub(crate) fn paint_layout(app: &mut SlideApp, ui: &Ui, r: Rect, li: usize) -> Option<Rect> {
    let doc = app.session.active()?;
    let tex = app.textures.layout(ui.ctx(), &doc.doc, li)?;
    let size = tex.size_vec2();
    let k = (r.width() / size.x.max(1.0)).min(r.height() / size.y.max(1.0));
    let at = crate::textures::device_pixel_rect(Rect::from_center_size(r.center(), size * k), ui.ctx().pixels_per_point());
    ui.painter().image(tex.id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    Some(at)
}

pub(super) fn layout_menu(app: &mut SlideApp, ui: &mut Ui, cmd: &str) {
    let layouts: Vec<(String, deckcraft_model::LayoutId)> = app
        .session
        .active()
        .and_then(|d| d.doc.masters.first().map(|m| m.layouts.iter().map(|l| (l.name.clone(), l.id)).collect()))
        .unwrap_or_default();
    // Four to a row in the menu; in a side pane, two across its width.
    let pane = widgets::pane_mode();
    let per_row = if pane { 2 } else { 4 };
    let tw = if pane { ((ui.available_width() - 6.0) / 2.0).floor().max(60.0) } else { 96.0 };
    let th = (tw * 54.0 / 96.0).round();
    egui::Grid::new(("layouts", cmd)).spacing(vec2(6.0, 6.0)).show(ui, |ui| {
        for (k, (name, id)) in layouts.iter().enumerate() {
            let idx = app.session.active().and_then(|d| d.doc.masters.first().and_then(|m| m.layouts.iter().position(|l| l.id == *id)));
            let resp = ui.vertical(|ui| {
                let (rect, resp) = ui.allocate_exact_size(vec2(tw, th), Sense::click());
                if let Some(li) = idx {
                    paint_layout(app, ui, rect, li);
                }
                let t = Tokens::get(ui.ctx());
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::ZERO,
                    Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, if resp.hovered() { t.accent } else { t.border }),
                    egui::StrokeKind::Outside,
                );
                ui.add_sized(vec2(tw, 14.0), egui::Label::new(egui::RichText::new(name).size(10.5)).truncate());
                resp
            });
            if resp.inner.clicked() {
                run(app, cmd, json!({"layout": id.0}));
                ui.close();
            }
            if k % per_row == per_row - 1 {
                ui.end_row();
            }
        }
    });
}

/// Compact 3-column live thumbnail grid for right-click Layout submenus (canvas and slide list),
/// highlighting the active slide's layout in gold.
pub(crate) fn layout_submenu_grid(app: &mut SlideApp, ui: &mut Ui) {
    let (current, layouts): (Option<deckcraft_model::LayoutId>, Vec<(String, deckcraft_model::LayoutId)>) = app
        .session
        .active()
        .map(|d| {
            let cur = d.current_slide().map(|s| s.layout);
            let list = d.doc.masters.first().map(|m| m.layouts.iter().map(|l| (l.name.clone(), l.id)).collect()).unwrap_or_default();
            (cur, list)
        })
        .unwrap_or_default();
    let per_row = 3;
    let tw = 90.0;
    let th = 50.0;
    let pad = 4.0;
    let cell_w = tw + pad * 2.0;
    let cell_h = th + 18.0 + pad * 2.0;
    let c = krub_icons::kit::Colors::of(ui);
    let t = Tokens::get(ui.ctx());
    let mut picked = None;
    egui::Grid::new("context_layout_grid").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
        for (k, (name, id)) in layouts.iter().enumerate() {
            let label = tl!(name);
            let on = current == Some(*id);
            let (tile, resp) = ui.allocate_exact_size(vec2(cell_w, cell_h), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            let bg = if on {
                c.gold
            } else if resp.hovered() {
                t.hover
            } else {
                Color32::TRANSPARENT
            };
            if bg != Color32::TRANSPARENT {
                ui.painter().rect_filled(tile, CornerRadius::same(6), bg);
            }
            if on {
                ui.painter().rect_stroke(tile, CornerRadius::same(6), Stroke::new(1.5, c.gold_border), egui::StrokeKind::Inside);
            }
            let thumb = Rect::from_min_size(pos2(tile.left() + pad, tile.top() + pad), vec2(tw, th));
            let at = paint_layout(app, ui, thumb, k).unwrap_or(thumb);
            let border_col = if on {
                c.gold_border
            } else if resp.hovered() {
                t.accent
            } else {
                c.border
            };
            ui.painter().rect_stroke(at, CornerRadius::same(2), Stroke::new(1.0, border_col), egui::StrokeKind::Outside);
            let text_rect = Rect::from_min_max(pos2(tile.left() + pad, thumb.bottom() + 2.0), pos2(tile.right() - pad, tile.bottom() - 2.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
            child.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(label).size(11.0).color(t.text)).truncate().selectable(false));
            });
            if resp.on_hover_text(label).clicked() {
                picked = Some(*id);
            }
            if k % per_row == per_row - 1 {
                ui.end_row();
            }
        }
    });
    if let Some(id) = picked {
        let _ = app.run("slide.layout", json!({"layout": id.0}));
        ui.close();
    }
}

/// Render the Home Slides group: New Slide, Layout, Reset, and Section controls.
fn slides_group(app: &mut SlideApp, ui: &mut Ui) {
    group(ui, |ui| {
        let (main, arrow) = crate::widgets::own_tip(|| big_button_ex(ui, Icon::NewSlide, tl!("New\nSlide"), enabled(app, "slide.new"), true, false));
        if main.on_hover_text(tl!("New Slide (⇧⌘N)")).clicked() {
            run(app, "slide.new", json!({}));
        }
        if let Some(a) = arrow {
            egui::Popup::menu(&a).width(420.0).show(|ui| new_slide_menu(app, ui));
        }
        // Reset and Section are in the Slides side pane (owner, 2026-12-06: one-line ribbon).
        let (main, arrow) = small_button_ex(ui, Icon::Layout, tl!("Layout"), enabled(app, "slide.layout"), false, true);
        if let Some(arrow) = arrow {
            widgets::split_menu(&main, &arrow, |ui| layout_menu(app, ui, "slide.layout"));
        }
    });
}

/// The New Slide button's menu: layouts, duplication, outline import and slide reuse.
pub(crate) fn new_slide_menu(app: &mut SlideApp, ui: &mut Ui) {
    layout_menu(app, ui, "slide.new");
    ui.separator();
    if ui.button(tl!("Duplicate Selected Slides")).clicked() {
        run(app, "slide.duplicate", json!({}));
    }
    if ui.button(tl!("Slides from Outline…")).clicked() {
        app.dialog = Some(crate::dialogs::Dialog::new("outline"));
    }
    let desktop = app.services.pick_open.is_some();
    for (label, keep) in [("Reuse Slides…", false), ("Reuse Slides (Keep Source Formatting)…", true)] {
        let r = ui.add_enabled(desktop, egui::Button::new(label));
        if r.clicked() {
            run(app, "app.reuseSlidesDialog", json!({"keepFormatting": keep}));
        }
        r.on_disabled_hover_text(tl!("Choosing a presentation to reuse needs the desktop app"));
    }
}

/// The Section split button's menu.
pub(crate) fn section_menu(app: &mut SlideApp, ui: &mut Ui) {
    if widgets::icon_menu_item(ui, Icon::Section, tl!("Add Section"), true).clicked() {
        run(app, "section.add", json!({}));
    }
    if widgets::icon_menu_item(ui, Icon::Close, tl!("Remove All Sections"), true).clicked() {
        run(app, "section.removeAll", json!({}));
    }
}

pub fn font_families(app: &SlideApp) -> Vec<String> {
    let mut v = vec![];
    if let Some(m) = app.session.active().and_then(|d| d.doc.masters.first()) {
        v.push(m.theme.fonts.major.latin.clone());
        v.push(m.theme.fonts.minor.latin.clone());
    }
    v.extend(deckcraft_fonts::FontDb::global().families());
    v.dedup();
    v
}

fn font_group(app: &mut SlideApp, ui: &mut Ui, st: &Value) {
    let en = enabled(app, "format.bold");
    group(ui, |ui| {
        rows(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                // Home fits a 1440 pt window (`one_button_tests::home_fits_a_1440_window`).
                font_box(app, ui, st, 126.0);
                size_box(app, ui, st, 54.0);
                toggle(app, ui, Icon::FontGrow, tl!("Increase Font Size"), "format.grow", false);
                toggle(app, ui, Icon::FontShrink, tl!("Decrease Font Size"), "format.shrink", false);
                toggle(app, ui, Icon::ClearFormatting, tl!("Clear All Formatting"), "format.clear", false);
            });
            crate::ribbon_layout::row_gap(ui);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                let b = |k: &str| st.get(k).and_then(Value::as_bool).unwrap_or(false);
                toggle(app, ui, Icon::Bold, tl!("Bold"), "format.bold", b("bold"));
                toggle(app, ui, Icon::Italic, tl!("Italic"), "format.italic", b("italic"));
                toggle(app, ui, Icon::Underline, tl!("Underline"), "format.underline", b("underline"));
                toggle(app, ui, Icon::Strikethrough, tl!("Strikethrough"), "format.strikethrough", b("strike"));
                // Superscript, Subscript, Character Spacing and Change Case are in the Text side
                // pane (owner, 2026-12-06: one-line ribbon).
                let sc = scheme(app);
                // The icon applies the colour it shows, the last one picked.
                let shown = |c: &deckcraft_model::ColorRef| theme::to_color32(c.resolve(&sc, None));
                let color = app.ui.highlight_color.clone();
                let (m, a) = color_split(ui, Icon::Highlight, tl!("Text Highlight Color"), shown(&color), en);
                if m.clicked() {
                    run(app, "format.highlight", json!({"color": cref_param(&color)}));
                }
                widgets::color_popup(&a).show(|ui| super::side_panels::colors(app, ui, Part::Highlight));
                let color = app.ui.font_color.clone();
                let (m, a) = color_split(ui, Icon::FontColor, tl!("Font Color"), shown(&color), en);
                if m.clicked() {
                    run(app, "format.color", json!({"color": cref_param(&color)}));
                }
                widgets::color_popup(&a).show(|ui| super::side_panels::colors(app, ui, Part::FontColor));
            });
        });
    });
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FontCategory {
    #[default]
    All,
    Sipa,
    Tlwg,
    Google,
    Other,
}

impl FontCategory {
    const ALL: [Self; 5] = [Self::All, Self::Sipa, Self::Tlwg, Self::Google, Self::Other];

    fn pill(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Sipa => "SIPA",
            Self::Tlwg => "TLWG",
            Self::Google => "Google",
            Self::Other => "Other",
        }
    }

    fn heading(self) -> &'static str {
        match self {
            Self::All => "All Fonts",
            Self::Sipa => "SIPA (ฟอนต์แห่งชาติ)",
            Self::Tlwg => "TLWG",
            Self::Google => "Google Fonts",
            Self::Other => "Other Fonts",
        }
    }
}

fn font_category(name: &str) -> FontCategory {
    if name.starts_with("TH ") {
        return FontCategory::Sipa;
    }
    const TLWG: &[&str] = &["Garuda", "Kinnari", "Laksaman", "Loma", "Lomaputta", "Norasi", "Purisa", "Sawasdee", "Tlwg", "Umpush", "Waree"];
    if TLWG.iter().any(|p| name == *p || name.starts_with(p)) {
        return FontCategory::Tlwg;
    }
    const GOOGLE: &[&str] = &[
        "Anuphan",
        "Arimo",
        "Athiti",
        "Bai Jamjuree",
        "Caladea",
        "Carlito",
        "Chakra Petch",
        "Charm",
        "Chonburi",
        "Cousine",
        "Fahkwang",
        "IBM Plex",
        "Inter",
        "Itim",
        "JetBrains Mono",
        "Kanit",
        "K2D",
        "Kodchasan",
        "KoHo",
        "Krub",
        "Lato",
        "Mali",
        "Mitr",
        "Montserrat",
        "Niramit",
        "Noto ",
        "Open Sans",
        "Pattaya",
        "Poppins",
        "Pridi",
        "Prompt",
        "Roboto",
        "Sarabun",
        "Source Sans",
        "Sriracha",
        "Srisakdi",
        "Taviraj",
        "Tinos",
        "Trirong",
    ];
    if GOOGLE.iter().any(|p| name == *p || name.starts_with(p)) {
        return FontCategory::Google;
    }
    FontCategory::Other
}

/// The font name box `width` wide (the ribbon's and the Text side pane's).
pub(super) fn font_box(app: &mut SlideApp, ui: &mut Ui, st: &Value, width: f32) {
    let en = enabled(app, "format.bold");
    let font = st.get("font").and_then(Value::as_str).unwrap_or("").to_string();
    // On the web the list stays open with nothing selected, so Add Font… is always there.
    let list_en = en || app.services.store_font.is_some();
    widgets::dropdown_closing(ui, "Font", &font, width, list_en, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| font_items(app, ui));
}

/// The list of the font box: theme fonts, then the pinned fonts and every font
/// ([`krub_icons::fonts`]). It has to stay open while fonts are pinned in it.
pub(super) fn font_items(app: &mut SlideApp, ui: &mut Ui) {
    let en = enabled(app, "format.bold");
    let fams = font_families(app);
    let theme_fonts: Vec<String> = fams.iter().take(2).cloned().collect();
    let t = crate::theme::Tokens::get(ui.ctx());
    let themed = if theme_fonts.len() == 2 { 2 } else { 0 };
    let all = fams.get(themed..).unwrap_or_default();
    let cat_id = egui::Id::unique("deckcraft_font_list_category");
    let mut active: FontCategory = ui.ctx().data(|d| d.get_temp(cat_id)).unwrap_or_default();
    let count_for = |c: FontCategory| match c {
        FontCategory::All => all.len(),
        _ => all.iter().filter(|n| font_category(n) == c).count(),
    };
    if active != FontCategory::All && count_for(active) == 0 {
        active = FontCategory::All;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for c in FontCategory::ALL {
            if c != FontCategory::All && count_for(c) == 0 {
                continue;
            }
            let label = if c == FontCategory::All { tl!("All") } else { c.pill() };
            let selected = active == c;
            let f = if selected { crate::theme::bold(11.5) } else { crate::theme::font(11.5) };
            let galley = ui.ctx().fonts_mut(|fm| fm.layout_no_wrap(label.to_string(), f.clone(), egui::Color32::WHITE));
            let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 20.0, 24.0), egui::Sense::click());
            let (fill, stroke, text_col) = if selected {
                (t.accent, egui::Stroke::NONE, egui::Color32::WHITE)
            } else if resp.hovered() {
                (t.hover, egui::Stroke::new(1.0, t.border), t.text)
            } else {
                (t.card, egui::Stroke::new(1.0, t.border), t.text)
            };
            ui.painter().rect(rect, egui::CornerRadius::same(12), fill, stroke, egui::StrokeKind::Inside);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, f, text_col);
            if resp.clicked() {
                active = c;
            }
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(cat_id, active));
    ui.add_space(4.0);
    let style = widgets::pin_style(ui);
    let pins = krub_icons::fonts::pinned(ui.ctx());
    let list_id = ui.scope_id().with("font_pins");
    let mut pick = |ui: &mut Ui, label: String, f: &str, k: usize, pinned: bool| {
        let b = ui.button(egui::RichText::new(label));
        let pin = krub_icons::fonts::pin_button(ui, list_id.with(k), b.rect, f, pinned, &style);
        if b.clicked() && !pin && en {
            run(app, "format.font", json!({"family": f}));
            ui.close();
        }
    };
    if active == FontCategory::All {
        for (k, f) in fams.iter().take(themed).enumerate() {
            let label = if k == 0 { format!("{f} (Headings)") } else { format!("{f} (Body)") };
            pick(ui, label, f, k, krub_icons::fonts::is_pinned(&pins, f));
        }
        if themed > 0 {
            ui.separator();
        }
        for (k, row) in krub_icons::fonts::rows(all, &pins).into_iter().enumerate() {
            match row {
                krub_icons::fonts::Row::Heading(h) => {
                    if h == krub_icons::fonts::ALL_FONTS {
                        ui.separator();
                    }
                    widgets::font_heading(ui, h);
                }
                krub_icons::fonts::Row::Font { index, pinned } => {
                    if let Some(f) = all.get(index) {
                        pick(ui, f.clone(), f, themed + k, pinned);
                    }
                }
            }
        }
    } else {
        let n = count_for(active);
        let (hr, _) = ui.allocate_exact_size(vec2(280.0, 22.0), egui::Sense::hover());
        ui.painter().rect_filled(hr, 3.0, t.hover);
        ui.painter().text(
            egui::pos2(hr.min.x + 8.0, hr.center().y),
            egui::Align2::LEFT_CENTER,
            format!("{} — {n}", active.heading()),
            crate::theme::bold(11.0),
            t.text,
        );
        ui.add_space(2.0);
        for (k, f) in all.iter().enumerate() {
            if font_category(f) == active {
                pick(ui, f.clone(), f, themed + k, krub_icons::fonts::is_pinned(&pins, f));
            }
        }
    }
    ui.separator();
    if app.services.store_font.is_some() {
        // The web can't read the computer's fonts: the person adds a font file.
        if ui.button(tl!("Add Font…")).clicked() {
            app.pick_font();
            ui.close();
        }
    } else if ui.button(tl!("Rescan Installed Fonts")).clicked() {
        // Fonts installed while DeckCraft runs (e.g. into ~/.local/share/fonts).
        run(app, "font.rescan", json!({}));
        ui.close();
    }
}

/// The font size box `width` wide.
pub(super) fn size_box(app: &mut SlideApp, ui: &mut Ui, st: &Value, width: f32) {
    let en = enabled(app, "format.bold");
    let size = st.get("size").and_then(Value::as_f64);
    let size_text = size.map(|s| widgets::fmt_num(s, "")).unwrap_or_default();
    dropdown(ui, "Font size", &size_text, width, en, |ui| size_items(app, ui));
}

/// The list of the font size box.
pub(super) fn size_items(app: &mut SlideApp, ui: &mut Ui) {
    for s in deckcraft_engine::cmd::format::SIZES.iter() {
        if ui.button(widgets::fmt_num(*s, "")).clicked() {
            run(app, "format.size", json!({"size": s}));
            ui.close();
        }
    }
}

/// Render paragraph formatting controls using the current paragraph state.
fn paragraph_group(app: &mut SlideApp, ui: &mut Ui, st: &Value) {
    let en = enabled(app, "format.bullets");
    group(ui, |ui| {
        rows(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                let b = |k: &str| st.get(k).and_then(Value::as_bool).unwrap_or(false);
                let (m, a) = small_button_named(ui, Icon::Bullets, "", "Bullets", en, b("bullets"), true);
                if m.on_hover_text(tl!("Bullets")).clicked() {
                    run(app, "format.bullets", json!({}));
                }
                if let Some(a) = a {
                    egui::Popup::menu(&a).show(|ui| {
                        if ui.button(tl!("None")).clicked() {
                            run(app, "format.bullets", json!({"on": false}));
                        }
                        for ch in ["•", "○", "■", "□", "◆", "➢", "✓", "–", "★"] {
                            if ui
                                .button(
                                    egui::RichText::new(crate::i18n::fmt(tl!("{ch}  Bullet"), &[("ch", super::side_panels::bullet_shown(ch))]))
                                        .size(14.0),
                                )
                                .clicked()
                            {
                                run(app, "format.bullets", json!({"on": true, "char": ch}));
                            }
                        }
                        ui.separator();
                        if ui.button(tl!("Bullets and Numbering…")).clicked() {
                            let mut dlg = crate::dialogs::Dialog::new("bullets");
                            dlg.fields.insert("tab".into(), "bulleted".into());
                            app.dialog = Some(dlg);
                        }
                    });
                }
                let (m, a) = small_button_named(ui, Icon::Numbering, "", "Numbering", en, b("numbering"), true);
                if m.on_hover_text(tl!("Numbering")).clicked() {
                    run(app, "format.numbering", json!({}));
                }
                if let Some(a) = a {
                    egui::Popup::menu(&a).show(|ui| {
                        if ui.button(tl!("None")).clicked() {
                            run(app, "format.numbering", json!({"on": false}));
                        }
                        for (label, sch) in [
                            ("1. 2. 3.", "arabicPeriod"),
                            ("1) 2) 3)", "arabicParenR"),
                            ("I. II. III.", "romanUcPeriod"),
                            ("i. ii. iii.", "romanLcPeriod"),
                            ("A. B. C.", "alphaUcPeriod"),
                            ("a) b) c)", "alphaLcParenR"),
                            ("a. b. c.", "alphaLcPeriod"),
                        ] {
                            if ui.button(label).clicked() {
                                run(app, "format.numbering", json!({"on": true, "scheme": sch}));
                            }
                        }
                        ui.separator();
                        if ui.button(tl!("Bullets and Numbering…")).clicked() {
                            let mut dlg = crate::dialogs::Dialog::new("bullets");
                            dlg.fields.insert("tab".into(), "numbered".into());
                            app.dialog = Some(dlg);
                        }
                    });
                }
            });
            crate::ribbon_layout::row_gap(ui);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                let al = st.get("align").and_then(Value::as_str).unwrap_or("");
                toggle(app, ui, Icon::AlignLeft, tl!("Align Left"), "format.alignLeft", al == "l");
                toggle(app, ui, Icon::AlignCenter, tl!("Center"), "format.alignCenter", al == "ctr");
                toggle(app, ui, Icon::AlignRight, tl!("Align Right"), "format.alignRight", al == "r");
                toggle(app, ui, Icon::Justify, tl!("Justify"), "format.justify", al == "just");
                toggle(app, ui, Icon::ThaiDistribute, tl!("Thai Distribution"), "format.thaiDistribute", al == "thaiDist");
                let r = icon_toggle(ui, Icon::LineSpacing, tl!("Line Spacing"), en, false);
                egui::Popup::menu(&r).show(|ui| {
                    for v in [1.0, 1.5, 2.0, 2.5, 3.0] {
                        if ui.button(format!("{v:.1}")).clicked() {
                            run(app, "format.lineSpacing", json!({"lines": v}));
                        }
                    }
                    if widgets::icon_menu_item(ui, Icon::Settings, tl!("Line Spacing Options…"), true).clicked() {
                        run(app, "format.paragraphDialog", json!({}));
                    }
                    if widgets::icon_menu_item(ui, Icon::Ruler, tl!("Tabs…"), true).clicked() {
                        app.dialog = Some(crate::dialogs::Dialog::new("tabs"));
                    }
                });
            });
        });
    });
}

/// Shapes and Text Box. Arrange, Quick Styles, fill, outline and effects are in the Shape
/// pane (owner, 2026-12-06: one-line ribbon).
fn drawing_group(app: &mut SlideApp, ui: &mut Ui) {
    group(ui, |ui| {
        big(app, ui, Icon::Picture, tl!("Picture"), "app.insertPictureDialog", json!({}));
        let en = enabled(app, "shape.insert");
        let r = crate::widgets::own_tip(|| big_button(ui, Icon::Shapes, tl!("Shapes"), en)).on_hover_text(tl!("Shapes"));
        egui::Popup::menu(&r).show(|ui| {
            if let Some(p) = shapes_gallery(ui) {
                app.session.set_tool(deckcraft_engine::ToolKind::Shape { preset: p.to_string() });
            }
        });
        big(app, ui, Icon::TextBox, tl!("Text Box"), "insert.textBox", json!({}));
    });
}

pub(super) fn home(app: &mut SlideApp, ui: &mut Ui) {
    let st = fmt_state(app);
    clipboard_group(app, ui);
    slides_group(app, ui);
    font_group(app, ui, &st);
    paragraph_group(app, ui, &st);
    drawing_group(app, ui);
    // Find and Replace. Replace Fonts, the Selection Pane and Design Ideas are in the side panel
    // (owner, 2026-12-06: one-line ribbon).
    group(ui, |ui| {
        small(app, ui, Icon::Search, tl!("Find"), "app.find", json!({}));
        small(app, ui, Icon::Spelling, tl!("Replace"), "app.replace", json!({}));
    });
}
