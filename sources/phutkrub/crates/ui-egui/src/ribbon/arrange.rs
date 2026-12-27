use super::{Icon, ShapeId, SlideApp, Ui, enabled, json, menu_item, picture_menu_item, theme, widgets};

pub fn arrange_menu(app: &mut SlideApp, ui: &mut Ui) {
    ui.label(egui::RichText::new(tl!("Order Objects")).font(theme::bold(12.0)));
    for (l, id, ic) in [
        ("Bring to Front", "arrange.bringToFront", Icon::BringToFront),
        ("Send to Back", "arrange.sendToBack", Icon::SendToBack),
        ("Bring Forward", "arrange.bringForward", Icon::BringForward),
        ("Send Backward", "arrange.sendBackward", Icon::SendBackward),
    ] {
        menu_item(app, ui, ic, l, id, json!({}));
    }
    ui.separator();
    ui.label(egui::RichText::new(tl!("Group Objects")).font(theme::bold(12.0)));
    menu_item(app, ui, Icon::Group, tl!("Group"), "arrange.group", json!({}));
    menu_item(app, ui, Icon::Ungroup, tl!("Ungroup"), "arrange.ungroup", json!({}));
    menu_item(app, ui, Icon::Group, tl!("Regroup"), "arrange.regroup", json!({}));
    ui.separator();
    ui.label(egui::RichText::new(tl!("Position Objects")).font(theme::bold(12.0)));
    ui.menu_button(tl!("Align"), |ui| align_menu(app, ui));
    ui.menu_button(tl!("Rotate"), |ui| {
        picture_menu_item(app, ui, "pm_rotate_right", tl!("Rotate Right 90°"), "arrange.rotateRight", json!({}));
        picture_menu_item(app, ui, "pm_rotate_left", tl!("Rotate Left 90°"), "arrange.rotateLeft", json!({}));
        picture_menu_item(app, ui, "pm_flip_vertical", tl!("Flip Vertical"), "arrange.flipVertical", json!({}));
        picture_menu_item(app, ui, "pm_flip_horizontal", tl!("Flip Horizontal"), "arrange.flipHorizontal", json!({}));
    });
    if ui.button(tl!("Selection Pane…")).clicked() {
        let _ = app.run("view.pane", json!({"pane": "selection"}));
        ui.close();
    }
}

pub fn align_menu(app: &mut SlideApp, ui: &mut Ui) {
    let selection = app.session.active().map(|d| d.selection.shapes.clone()).unwrap_or_default();
    let to_slide = align_to_slide(app.align_to.as_ref(), &selection);
    let to = if to_slide { "slide" } else { "selection" };
    for (l, e, ic) in [
        ("Align Left", "left", Icon::AlignObjLeft),
        ("Align Center", "center", Icon::AlignObjCenter),
        ("Align Right", "right", Icon::AlignObjRight),
        ("Align Top", "top", Icon::AlignObjTop),
        ("Align Middle", "middle", Icon::AlignObjMiddle),
        ("Align Bottom", "bottom", Icon::AlignObjBottom),
    ] {
        menu_item(app, ui, ic, l, "arrange.align", json!({"edge": e, "to": to}));
    }
    ui.separator();
    menu_item(app, ui, Icon::DistributeH, tl!("Distribute Horizontally"), "arrange.distribute", json!({"dir": "horizontal", "to": to}));
    menu_item(app, ui, Icon::DistributeV, tl!("Distribute Vertically"), "arrange.distribute", json!({"dir": "vertical", "to": to}));
    ui.separator();
    let en = enabled(app, "arrange.align");
    for (l, slide) in [("Align to Slide", true), ("Align Selected Objects", false)] {
        if widgets::check_item(ui, l, en, to_slide == slide).clicked() {
            app.align_to = Some((selection.clone(), slide));
            ui.close();
        }
    }
}

/// Align to Slide or to the selected objects, as in PowerPoint: one object aligns to the slide and
/// several to each other, unless the other choice was ticked for this same selection.
pub fn align_to_slide(choice: Option<&(Vec<ShapeId>, bool)>, selection: &[ShapeId]) -> bool {
    match choice {
        Some((ids, to_slide)) if ids.as_slice() == selection => *to_slide,
        _ => selection.len() < 2,
    }
}
