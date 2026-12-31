//! KaeKrub: the status bar under the document, as the KrubOffice drafts draw it: the paper size, then the view
//! controls (the rail's page box, zoom and display controls, moved here) at the end.

use craft::theme::TypeRole;
use craft::ui::contract::{Show as _, ShowContainer as _};
use craft::ui::display::Text;
use egui::Ui;

use crate::PdfCraftApp;

const CONTEXT: &str = "KaeKrub ribbon";

/// The status bar's row; empty without a document page to describe. The view controls end the row.
pub(crate) fn show(app: &mut PdfCraftApp, ui: &mut Ui) {
    // The bar's buttons and fields at the compact density's small size, so they fit inside the bar's height, as
    // KhianKrub's small status bar buttons do.
    let scope = craft::ui::runtime::env::ThemeScope::new().density(craft::theme::Size::Compact);
    craft::ui::layout_components::Stack::new().theme(scope).fill().show(ui, |ui, _| {
        craft::ui::runtime::env::with_env(ui, |o| o.size = Some(craft::theme::ControlSize::Sm), |ui| show_in(app, ui));
    });
}

fn show_in(app: &mut PdfCraftApp, ui: &mut Ui) {
    let Some((index, id)) = app.active_ids() else { return };
    let Some(doc) = app.session.get(id) else { return };
    let Some(current) = app.views.get(index).map(|view| view.current()) else { return };
    let Some(page) = doc.info.pages.get(current) else { return };
    let size = paper(f64::from(page.width.max(1.0)), f64::from(page.height.max(1.0)));
    ui.horizontal_centered(|ui| {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            super::view_rail::show_status_page(app, ui);
        });
        ui.add_space(14.0);
        Text::new(size).role(TypeRole::Caption).show(ui);
        // The controls' row is as wide as it was last frame: the room before it pushes it to the end.
        let id = ui.scope_id().with("kaekrub-status-controls");
        let last: f32 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(0.0);
        // The bar's container measures its content once with no width limit: no room to push then.
        let room = ui.available_width() - last - 8.0;
        ui.add_space(if room.is_finite() { room.max(12.0) } else { 12.0 });
        let row = ui.horizontal(|ui| super::view_rail::show_status(app, ui)).response.rect.width();
        ui.ctx().data_mut(|d| d.insert_temp(id, row));
    });
}

/// The page's size as the status bar names it: "A4 · 210 × 297 mm" for a standard paper size (either way round),
/// else the size alone, from `width` × `height` points.
fn paper(width: f64, height: f64) -> String {
    const NAMED: &[(&str, f64, f64)] =
        &[("A3", 842.0, 1191.0), ("A4", 595.0, 842.0), ("A5", 420.0, 595.0), ("Letter", 612.0, 792.0), ("Legal", 612.0, 1008.0)];
    let mm = |points: f64| (points * 25.4 / 72.0).round();
    let near = |a: f64, b: f64| (a - b).abs() <= 3.0;
    let size = format!("{} × {} {}", mm(width), mm(height), tl_ctx!(CONTEXT, "mm"));
    match NAMED.iter().find(|(_, w, h)| (near(width, *w) && near(height, *h)) || (near(width, *h) && near(height, *w))) {
        Some((name, _, _)) => format!("{name} · {size}"),
        None => size,
    }
}

#[cfg(test)]
mod tests {
    use super::paper;

    #[test]
    fn a_standard_page_is_named_either_way_round() {
        assert!(paper(595.3, 841.9).starts_with("A4 · 210 × 297"), "{}", paper(595.3, 841.9));
        assert!(paper(841.9, 595.3).starts_with("A4 · 297 × 210"));
        assert!(!paper(500.0, 500.0).contains('·'), "an odd size has no name");
    }
}
