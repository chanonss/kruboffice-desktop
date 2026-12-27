//! The Data Tools side pane.

use super::{Icon, SheetApp, Ui, json};

/// The Data Tools pane (owner, 2026-12-06): what the one-line Data tab leaves out.
pub(super) fn data_tools_pane(app: &mut SheetApp, ui: &mut Ui) {
    use super::side_panels::{Picture::I, pills};
    use crate::widgets::pane_section;
    use krub_icons::kit;
    pane_section(ui, "Sort & Filter", |ui| {
        pills(app, ui, &[(I(Icon::Filter), "Advanced Filter", "Advanced Filter", "dialog:advancedFilter", json!({}))]);
    });
    pane_section(ui, "Fill Data", |ui| pills(app, ui, &[(I(Icon::FillDown), "Flash Fill", "Flash Fill", "edit.flashFill", json!({}))]));
    pane_section(ui, "Forecast", |ui| {
        let lang = app.ui.language;
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            let draw = |ui: &Ui, r: egui::Rect, ink: egui::Color32| crate::widgets::paint_icon(ui, r, Icon::Calc, ink);
            let what_if = kit::Pill::new(lang.tr("What-If Analysis")).pic(kit::Pic::Draw(&draw)).menu().width(w).show(ui);
            egui::Popup::menu(&what_if).show(|ui| {
                ui.set_width(200.0);
                for (label, id) in
                    [("Goal Seek…", "dialog:goalSeek"), ("Scenario Manager…", "data.scenarioManager"), ("Data Table…", "data.dataTable")]
                {
                    let r = kit::list_row(ui, lang.tr(label), None, false);
                    super::controls::run_menu_item(app, ui, &r, id, &json!({}));
                }
            });
            pills_here(app, ui, w, Icon::ChartLine, "Forecast Sheet", "dialog:forecastSheet");
        });
    });
    pane_section(ui, "Outline", |ui| {
        pills(
            app,
            ui,
            &[
                (I(Icon::Subtotal), "Subtotal", "Subtotal", "dialog:subtotal", json!({})),
                (I(Icon::Settings), "Outline Settings", "Outline Settings", "dialog:outlineSettings", json!({})),
                (I(Icon::Plus), "Show Detail", "Show Detail", "data.showDetail", json!({})),
                (I(Icon::Minus), "Hide Detail", "Hide Detail", "data.hideDetail", json!({})),
            ],
        );
    });
    pane_section(ui, "Analysis", |ui| {
        pills(
            app,
            ui,
            &[
                (I(Icon::ChartBar), "Data Analysis", "Data Analysis", "dialog:analysisToolPak", json!({})),
                (I(Icon::Function), "Solver", "Solver", "dialog:solver", json!({})),
            ],
        );
    });
}

/// One command's pill, `w` across, in a grid with others of their own kind.
fn pills_here(app: &mut SheetApp, ui: &mut Ui, w: f32, icon: Icon, name: &str, id: &str) {
    let draw = |ui: &Ui, r: egui::Rect, ink: egui::Color32| crate::widgets::paint_icon(ui, r, icon, ink);
    let r = krub_icons::kit::Pill::new(app.ui.language.tr(name)).pic(krub_icons::kit::Pic::Draw(&draw)).width(w).show(ui);
    super::controls::run_menu_item(app, ui, &r, id, &json!({}));
}
