use super::arrange::arrange_group;
use super::galleries::smartart_gallery;
use super::{Icon, SlideApp, Ui, Value, big_button, json, rows, run, small_button, small_button_ex, widgets};

/// SmartArt Design: Create Graphic (Text Pane, Add Shape, Promote, Demote, Remove) and Layouts.
pub(super) fn smartart_design(app: &mut SlideApp, ui: &mut Ui) {
    let sel = app.session.active().and_then(deckcraft_engine::cmd::smartart::selected);
    let row = app.ui.smartart_row;
    let (gid, n, kind, style, colors) = match &sel {
        Some((id, d)) => (Some(id.0), d.nodes.len(), d.kind.clone(), d.style.clone(), d.colors.clone()),
        None => (None, 0, String::new(), String::new(), String::new()),
    };
    let at = row.min(n.saturating_sub(1));
    crate::widgets::group_named(ui, "Create Graphic", |ui| {
        if crate::widgets::own_tip(|| big_button(ui, Icon::SmartArt, tl!("Text\nPane"), gid.is_some()))
            .on_hover_text(tl!("Type and organise the diagram's text"))
            .clicked()
        {
            run(app, "view.pane", json!({"pane": "smartart", "toggle": true}));
        }
        rows(ui, |ui| {
            widgets::line(ui, |ui| {
                let (main, arrow) = small_button_ex(ui, Icon::Plus, tl!("Add Shape"), gid.is_some(), false, true);
                if let Some(arrow) = arrow {
                    widgets::split_menu(&main, &arrow, |ui| {
                        for (label, pos) in [
                            ("Add Shape After", "after"),
                            ("Add Shape Before", "before"),
                            ("Add Shape Above", "above"),
                            ("Add Shape Below", "below"),
                            ("Add Assistant", "assistant"),
                        ] {
                            if ui.button(label).clicked() {
                                let index = if n == 0 { Value::Null } else { json!(at) };
                                run(app, "smartArt.addNode", json!({"id": gid, "index": index, "position": pos}));
                            }
                        }
                    });
                }
            });
            crate::ribbon_layout::row_gap(ui);
            widgets::line(ui, |ui| {
                if small_button(ui, Icon::DecreaseIndent, tl!("Promote"), n > 0, false).clicked() {
                    run(app, "smartArt.promote", json!({"id": gid, "index": at}));
                }
                if small_button(ui, Icon::IncreaseIndent, tl!("Demote"), n > 0, false).clicked() {
                    run(app, "smartArt.demote", json!({"id": gid, "index": at}));
                }
            });
        });
        let pictures = kind.starts_with("picture");
        rows(ui, |ui| {
            if crate::widgets::own_tip(|| small_button(ui, Icon::Picture, tl!("Insert Picture"), pictures && n > 0, false))
                .on_hover_text(tl!("Put a picture in the selected node's picture placeholder"))
                .clicked()
            {
                run(app, "app.smartArtPictureDialog", json!({"id": gid, "index": at}));
            }
        });
    });
    crate::widgets::group_named(ui, "Change Layout", |ui| {
        rows(ui, |ui| {
            let (main, arrow) = small_button_ex(ui, Icon::Layout, tl!("Layouts"), gid.is_some(), false, true);
            let outline = sel.as_ref().map(|(_, d)| d.nodes.clone());
            if let Some(arrow) = arrow {
                widgets::split_menu(&main, &arrow, |ui| {
                    smartart_gallery(app, ui, "smartArt.layout", json!({"id": gid}), &kind, (&style, &colors), outline.as_deref());
                });
            }
            let (main, arrow) = small_button_ex(ui, Icon::Layout, tl!("Convert"), gid.is_some(), false, true);
            if let Some(arrow) = arrow {
                widgets::split_menu(&main, &arrow, |ui| {
                    if ui.button(tl!("Convert to Text")).clicked() {
                        run(app, "smartArt.toText", json!({"id": gid}));
                    }
                    if ui.button(tl!("Convert to Shapes")).clicked() {
                        run(app, "smartArt.toShapes", json!({"id": gid}));
                    }
                });
            }
        });
    });
    crate::widgets::group_named(ui, "Diagram Styles", |ui| {
        rows(ui, |ui| {
            let (main, arrow) = small_button_ex(ui, Icon::ChangeChartType, tl!("Change Colors"), gid.is_some(), false, true);
            if let Some(arrow) = arrow {
                widgets::split_menu(&main, &arrow, |ui| {
                    for (k, label) in deckcraft_engine::cmd::smartart::COLORS {
                        if matches!(k, "range23" | "accent1" | "accent1Grad") {
                            ui.separator();
                        }
                        let on = colors == k || (colors.is_empty() && k == "colorful");
                        if ui.selectable_label(on, label).clicked() {
                            run(app, "smartArt.colors", json!({"id": gid, "colors": k}));
                        }
                    }
                });
            }
            let (main, arrow) = small_button_ex(ui, Icon::SmartArt, tl!("Diagram Styles"), gid.is_some(), false, true);
            if let Some(arrow) = arrow {
                widgets::split_menu(&main, &arrow, |ui| {
                    for (k, label) in deckcraft_engine::cmd::smartart::STYLES {
                        if k == "polished" {
                            ui.separator();
                            ui.label(tl!("3-D"));
                        }
                        let on = style == k || (style.is_empty() && k == "flat");
                        if ui.selectable_label(on, label).clicked() {
                            run(app, "smartArt.style", json!({"id": gid, "style": k}));
                        }
                    }
                });
            }
        });
    });
    arrange_group(app, ui);
}
