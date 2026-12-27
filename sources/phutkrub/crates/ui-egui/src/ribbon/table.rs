//! The table menus of the Table pane ([`crate::panels::table_pane`]): every table style, and the
//! borders with their pictures.

use super::{Color32, CornerRadius, Rect, Sense, SlideApp, Stroke, Ui, json, pos2, run, scheme, theme, vec2};

/// Every table style as a picture; a click gives it to the selected table.
pub(crate) fn table_style_menu(app: &mut SlideApp, ui: &mut Ui) {
    let sc = scheme(app);
    ui.horizontal_wrapped(|ui| {
        for (id, label) in deckcraft_model::table::table_styles() {
            let (r, resp) = ui.allocate_exact_size(vec2(48.0, 36.0), Sense::click());
            paint_table_style(ui.painter(), r.shrink(2.0), &id, &sc);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!(&label)));
            if resp.on_hover_text(tl!(&label)).clicked() {
                run(app, "table.style", json!({"style": id}));
                ui.close();
            }
        }
    });
}

pub fn paint_table_style(p: &egui::Painter, r: Rect, id: &str, sc: &deckcraft_color::ColorScheme) {
    let slot = match id.rsplit('-').next().unwrap_or("accent1") {
        "accent2" => deckcraft_color::SchemeSlot::Accent2,
        "accent3" => deckcraft_color::SchemeSlot::Accent3,
        "accent4" => deckcraft_color::SchemeSlot::Accent4,
        "accent5" => deckcraft_color::SchemeSlot::Accent5,
        "accent6" => deckcraft_color::SchemeSlot::Accent6,
        "tx1" => deckcraft_color::SchemeSlot::Dk1,
        _ => deckcraft_color::SchemeSlot::Accent1,
    };
    let a = theme::to_color32(sc.get(slot));
    // pane_guard: a picture of the style on a white slide
    let (white, black, grey) = (Color32::WHITE, Color32::BLACK, Color32::GRAY);
    let kind = id.split('-').next().unwrap_or("");
    for row in 0..4 {
        let y = r.min.y + row as f32 * r.height() / 4.0;
        let rr = Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), r.height() / 4.0));
        let c = match (kind, row) {
            ("none", _) | ("grid", _) => white,
            ("light1", 0) | ("light2", _) => white,
            ("dark1", 0) => black,
            ("dark1", _) => a.lerp_to_gamma(black, 0.3),
            (_, 0) => a,
            (_, k) if k % 2 == 1 => a.lerp_to_gamma(white, 0.6),
            _ => a.lerp_to_gamma(white, 0.8),
        };
        p.rect_filled(rr, CornerRadius::ZERO, c);
        p.line_segment([rr.left_bottom(), rr.right_bottom()], Stroke::new(0.5, if kind == "grid" { grey } else { white }));
    }
    if kind == "grid" || kind == "light2" {
        p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(0.8, if kind == "grid" { grey } else { a }), egui::StrokeKind::Inside);
    }
}

/// The Borders menu, KhianKrub's order and pictures: the sides, then none, all, outside and inside,
/// then the inside lines and diagonals. The lines picked.
pub(crate) fn border_menu(ui: &mut Ui) -> Option<&'static str> {
    let groups: [&[(&str, &'static str)]; 3] = [
        &[("Bottom Border", "bottom"), ("Top Border", "top"), ("Left Border", "left"), ("Right Border", "right")],
        &[("No Border", "none"), ("All Borders", "all"), ("Outside Borders", "outside"), ("Inside Borders", "inside")],
        &[
            ("Inside Horizontal Border", "insideH"),
            ("Inside Vertical Border", "insideV"),
            ("Diagonal Down Border", "diagDown"),
            ("Diagonal Up Border", "diagUp"),
        ],
    ];
    let mut picked = None;
    for (i, items) in groups.iter().enumerate() {
        if i > 0 {
            ui.separator();
        }
        for (label, which) in items.iter() {
            if border_item(ui, label, which) {
                picked = Some(*which);
                ui.close();
            }
        }
    }
    picked
}

/// A Borders menu item with KhianKrub's picture of the borders it sets: a 2 × 2 table whose set
/// borders are solid and the rest dotted (the shared `krub-icons` `tb_*` pictures).
fn border_item(ui: &mut Ui, label: &str, which: &str) -> bool {
    let atom = egui::IdSalt::new(("border picture", which));
    // pane_guard: an item of a menu, like every other menu's
    let resp = egui::Button::new((egui::Atom::custom(atom, vec2(24.0, 20.0)), tl!(label))).min_size(vec2(220.0, 28.0)).atom_ui(ui);
    if let Some(r) = resp.rect(atom) {
        let t = theme::Tokens::of(ui);
        krub_icons::menu::paint(ui.painter(), r, &format!("tb_{which}"), t.text, t.accent);
    }
    resp.response.clicked()
}
