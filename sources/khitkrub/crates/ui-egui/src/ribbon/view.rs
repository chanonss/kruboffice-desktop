use super::controls::{act, control_keytip, icon_menu_items, invoke, keytip, popup_command, sep};
use super::{Icon, Rect, SheetApp, Tokens, Ui, big_button, json, keytip_table, pos2, small_button, theme, vec2};

/// Draws the View tab: view modes, ruler/gridlines/formula-bar/headings toggles, zoom, freeze panes, theme, animations, interface size and language.
pub(super) fn view(app: &mut SheetApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let _ = t;
    for (icon, label, cmd) in [
        (Icon::Normal, "Normal", "view.normal"),
        (Icon::PageBreak, "Page Break\nPreview", "view.pageBreakPreview"),
        (Icon::PageLayout, "Page\nLayout", "view.pageLayout"),
    ] {
        let __k = big_button(ui, icon, label, label, false);
        control_keytip(app, ui, &__k, cmd);
        if __k.clicked() {
            act(app, cmd, json!({}));
        }
    }
    sep(ui);
    let s = app.session.active().and_then(|d| d.wb.active().map(|s| (s.show_gridlines, s.show_headings))).unwrap_or((true, true));
    let page_layout =
        app.session.active().and_then(|d| d.wb.active().map(|s| s.view == gridcraft_engine::model::SheetViewMode::PageLayout)).unwrap_or(false);
    crate::ribbon_layout::column_top(ui, |ui| {
        let ruler = !app.session.hide_ruler;
        let resp = ui.add_enabled_ui(page_layout, |ui| super::small_toggle_button(ui, Icon::Margins, "Ruler", "Ruler", ruler)).inner;
        control_keytip(app, ui, &resp, "view.ruler");
        if resp.clicked() {
            act(app, "view.ruler", json!({"on": !ruler}));
        }
        let resp = super::small_toggle_button(ui, Icon::Gridlines, "Gridlines", "Gridlines", s.0);
        control_keytip(app, ui, &resp, "view.gridlines");
        if resp.clicked() {
            act(app, "view.gridlines", json!({"on": !s.0}));
        }
    });
    ui.add_space(4.0);
    crate::ribbon_layout::column_top(ui, |ui| {
        let formula_bar = app.session.prefs.formula_bar;
        let resp = super::small_toggle_button(ui, Icon::Fx, "Formula Bar", "Formula Bar", formula_bar);
        control_keytip(app, ui, &resp, "view.formulaBar");
        if resp.clicked() || invoke(app, "view.formulaBar") {
            act(app, "view.formulaBar", json!({"on": !formula_bar}));
        }
        let resp = super::small_toggle_button(ui, Icon::Table, "Headings", "Headings", s.1);
        control_keytip(app, ui, &resp, "view.headings");
        if resp.clicked() {
            act(app, "view.headings", json!({"on": !s.1}));
        }
    });
    sep(ui);
    // Zoom: the dialog as a big button, the two quick zooms beside it in two rows.
    let __k = big_button(ui, Icon::Zoom, "Zoom", "Zoom…", false);
    control_keytip(app, ui, &__k, "dialog:zoom");
    if __k.clicked() {
        app.open_dialog("zoom", json!({}));
    }
    crate::ribbon_layout::column(ui, |ui| {
        let __k = small_button(ui, Icon::ZoomReset, "100%", "Zoom to 100%", false);
        control_keytip(app, ui, &__k, "view.zoom");
        if __k.clicked() || invoke(app, "view.zoom") {
            act(app, "view.zoom", json!({"percent": 100}));
        }
        let __k = small_button(ui, Icon::ZoomSelection, "Zoom to Selection", "Zoom to Selection", false);
        control_keytip(app, ui, &__k, "view.zoomToSelection");
        if __k.clicked() {
            let r = app.grid.cells_rect.unwrap_or(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 700.0)));
            act(app, "view.zoomToSelection", json!({"viewWidth": r.width(), "viewHeight": r.height()}));
        }
    });
    sep(ui);
    // Window: New Window, Arrange All and Freeze Panes in three rows, Switch Windows beside them.
    crate::ribbon_layout::column(ui, |ui| {
        ui.horizontal(|ui| {
            let __k = small_button(ui, Icon::NewFile, "New Window", "New Window", false);
            control_keytip(app, ui, &__k, "view.newWindow");
            if __k.clicked() {
                act(app, "view.newWindow", json!({}));
            }
            let __k = small_button(ui, Icon::Table, "Arrange All", "Arrange All", false);
            control_keytip(app, ui, &__k, "view.arrangeAll");
            if __k.clicked() {
                app.open_dialog("arrangeAll", json!({}));
            }
        });
        ui.add_space((crate::ribbon_layout::ROW_GAP - ui.spacing().item_spacing.y).max(0.0));
        ui.horizontal(|ui| {
            let fp = small_button(ui, Icon::Freeze, "Freeze Panes", "Freeze Panes", true);
            for sequence in keytip_table::group_extension(
                app.keytips.prefix().unwrap_or_default(),
                &["view.freezePanes", "view.freezeTopRow", "view.freezeFirstColumn"],
            ) {
                keytip(app, ui, sequence, fp.rect.center_bottom());
            }
            egui::Popup::menu(&fp).show(|ui| {
                icon_menu_items(
                    app,
                    ui,
                    &[
                        (Icon::Freeze, "Freeze Panes", "view.freezePanes", json!({})),
                        (Icon::Freeze, "Freeze Top Row", "view.freezeTopRow", json!({})),
                        (Icon::Freeze, "Freeze First Column", "view.freezeFirstColumn", json!({})),
                        (Icon::Freeze, "Unfreeze Panes", "view.unfreezePanes", json!({})),
                    ],
                );
            });
        });
    });
    switch_windows(app, ui);
}

/// View › Switch Windows: the open workbooks, the active one checked and unsaved ones marked;
/// choosing one brings it forward.
fn switch_windows(app: &mut SheetApp, ui: &mut Ui) {
    let anchor = big_button(ui, Icon::Book, "Switch\nWindows", "Switch Windows", true);
    anchor.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Switch Windows"));
    control_keytip(app, ui, &anchor, "view.switchWindows");
    let forced = std::mem::take(&mut app.open_switch_windows) | invoke(app, "view.switchWindows");
    egui::Popup::menu(&anchor).open_memory(popup_command(forced, anchor.clicked())).show(|ui| {
        for w in app.open_windows() {
            let label = theme::available_text(ui, &format!("{}{}", if w.active { "✓ " } else { "    " }, w.label()));
            if ui.add(egui::Button::selectable(w.active, label).min_size(vec2(220.0, 22.0))).clicked() {
                act(app, "view.switchWindows", json!({"window": w.window}));
                ui.close();
            }
        }
    });
}
