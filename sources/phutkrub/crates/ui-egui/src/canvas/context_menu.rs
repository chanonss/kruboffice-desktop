use super::{Hit, SlideApp, json};

pub(super) fn context_menu(app: &mut SlideApp, resp: &egui::Response) {
    // Right-clicking a vertex in Edit Points picks it for the point menu.
    if resp.secondary_clicked()
        && let Some(Hit::Vertex { path, index, .. }) = app.session.tool.hover.clone()
    {
        app.session.tool.edit_vertex = Some((path, index));
    }
    resp.context_menu(|ui| {
        // Accent colours (style A, owner 2026-11-25), as the same icons on the ribbon.
        let colour = !crate::theme::Tokens::get(ui.ctx()).flat_icons;
        krub_icons::tabler_colour::with_colour(&ui.ctx().clone(), colour, || menu_body(app, ui));
    });
}

fn menu_body(app: &mut SlideApp, ui: &mut egui::Ui) {
    {
        let editing = app.session.active().and_then(|d| app.session.tool.editing_points(d).and_then(|id| d.shape(id).cloned()));
        if let Some(sh) = editing {
            edit_points_menu(app, ui, &sh);
            return;
        }
        // A misspelt word under the pointer: its suggestions, then Ignore All and Add to Dictionary.
        if let Some(w) = app.squiggles.menu_word.clone() {
            spelling_menu(app, ui, &w);
        }
        let has_sel = app.session.active().is_some_and(|d| !d.selection.shapes.is_empty());
        for (pic, l, id) in [("cut", "Cut", "edit.cut"), ("copy", "Copy", "edit.copy"), ("paste", "Paste", "edit.paste")] {
            if crate::widgets::named_icon_menu_item(ui, pic, crate::i18n::t(l), crate::ribbon::enabled(app, id)).clicked() {
                let _ = app.run(id, json!({}));
                ui.close();
            }
        }
        ui.separator();
        // Right-clicking the text being edited keeps it (`PointerKind::ContextClick`): text items.
        let editing = app.session.active().is_some_and(|d| d.selection.text.as_ref().is_some_and(|t| !t.notes));
        if editing {
            text_items(app, ui);
        } else if has_sel {
            shape_items(app, ui);
        } else {
            slide_items(app, ui);
        }
    }
}

/// An outline drawn round for Close Path, the scissors for Open Path.
fn path_icon(id: &str) -> &'static str {
    if id == "shape.closePath" { "lasso" } else { "cut" }
}

fn edit_points_menu(app: &mut SlideApp, ui: &mut egui::Ui, sh: &deckcraft_model::Shape) {
    if let Some((path, index)) = app.session.tool.edit_segment {
        let cur = deckcraft_engine::cmd::points::segment_kind_of(sh, path, index);
        for (l, k) in [("Straight Segment", "straight"), ("Curved Segment", "curved")] {
            if ui.radio(cur == Some(k), crate::i18n::t(l)).clicked() {
                let _ = app.run("shape.segmentType", json!({"path": path, "segment": index, "type": k}));
                ui.close();
            }
        }
        // Each of these renumbers the points, so the picked segment is dropped.
        if crate::widgets::named_icon_menu_item(ui, "plus", tl!("Add Point"), true).clicked() {
            let t = app.session.tool.edit_segment_t.unwrap_or(0.5);
            let _ = app.run("shape.addPoint", json!({"path": path, "segment": index, "t": t}));
            app.session.tool.edit_segment = None;
            ui.close();
        }
        let closed = deckcraft_engine::cmd::points::closed_at(sh, path, index);
        if crate::widgets::named_icon_menu_item(ui, "delete", tl!("Delete Segment"), closed == Some(true)).clicked() {
            let _ = app.run("shape.deleteSegment", json!({"path": path, "segment": index}));
            app.session.tool.edit_segment = None;
            ui.close();
        }
        // Open Path opens the outline at the segment's start point.
        let (label, id, at) = match closed {
            Some(false) => ("Close Path", "shape.closePath", index),
            _ => ("Open Path", "shape.openPath", deckcraft_engine::cmd::points::segment_start_of(sh, path, index).unwrap_or(index)),
        };
        if crate::widgets::named_icon_menu_item(ui, path_icon(id), crate::i18n::t(label), true).clicked() {
            let _ = app.run(id, json!({"path": path, "index": at}));
            app.session.tool.edit_segment = None;
            ui.close();
        }
        ui.separator();
    } else if let Some((path, index)) = app.session.tool.edit_vertex {
        let cur = deckcraft_engine::cmd::points::kind_of(sh, path, index);
        for (l, k) in [("Smooth Point", "smooth"), ("Straight Point", "straight"), ("Corner Point", "corner")] {
            if ui.radio(cur == Some(k), crate::i18n::t(l)).clicked() {
                let _ = app.run("shape.pointType", json!({"path": path, "index": index, "type": k}));
                ui.close();
            }
        }
        if crate::widgets::named_icon_menu_item(ui, "delete", tl!("Delete Point"), true).clicked() {
            let _ = app.run("shape.deletePoint", json!({"path": path, "index": index}));
            app.session.tool.edit_vertex = None;
            ui.close();
        }
        let (label, id) = match deckcraft_engine::cmd::points::closed_at(sh, path, index) {
            Some(false) => ("Close Path", "shape.closePath"),
            _ => ("Open Path", "shape.openPath"),
        };
        if crate::widgets::named_icon_menu_item(ui, path_icon(id), crate::i18n::t(label), true).clicked() {
            let _ = app.run(id, json!({"path": path, "index": index}));
            // The points are numbered from the new start now.
            app.session.tool.edit_vertex = None;
            ui.close();
        }
        ui.separator();
    }
    if crate::widgets::named_icon_menu_item(ui, "close", tl!("Exit Edit Points"), true).clicked() {
        let _ = app.run("shape.editPoints", json!({"on": false}));
        ui.close();
    }
}

fn spelling_menu(app: &mut SlideApp, ui: &mut egui::Ui, w: &crate::squiggles::MenuWord) {
    if let Some(from) = w.delete_from {
        if crate::widgets::named_icon_menu_item(ui, "delete", tl!("Delete Repeated Word"), true).clicked() {
            let cut: String = format!("{}{}", " ".repeat(w.start - from), w.word);
            // The gap is spaces; take it from the text so tabs or no-break spaces match.
            let gap = app
                .session
                .active()
                .and_then(|st| match w.tag {
                    crate::squiggles::Tag::Shape { id, para } => st.shape(id)?.text.as_ref()?.paragraphs.get(para).map(|p| p.text()),
                    crate::squiggles::Tag::Cell { id, row, col, para } => match &st.shape(id)?.kind {
                        deckcraft_model::ShapeKind::Table(tb) => tb.cell(row, col)?.text.paragraphs.get(para).map(|p| p.text()),
                        _ => None,
                    },
                    crate::squiggles::Tag::Notes { .. } => None,
                })
                .map(|t| t.chars().skip(from).take(w.start + w.word.chars().count() - from).collect::<String>())
                .unwrap_or(cut);
            let mut p = json!({"para": 0, "start": from, "word": gap, "to": ""});
            if let Some(o) = p.as_object_mut() {
                match w.tag {
                    crate::squiggles::Tag::Shape { id, para } => {
                        o.insert("shape".into(), json!(id));
                        o.insert("para".into(), json!(para));
                    }
                    crate::squiggles::Tag::Cell { id, row, col, para } => {
                        o.insert("shape".into(), json!(id));
                        o.insert("row".into(), json!(row));
                        o.insert("col".into(), json!(col));
                        o.insert("para".into(), json!(para));
                    }
                    crate::squiggles::Tag::Notes { .. } => {}
                }
            }
            let _ = app.run("review.spellingChange", p);
            app.squiggles.menu_word = None;
            ui.close();
        }
    } else if w.suggestions.is_empty() {
        ui.label(egui::RichText::new(tl!("(no spelling suggestions)")).weak());
    }
    for to in &w.suggestions {
        if ui.button(egui::RichText::new(to).strong()).clicked() {
            let p = match w.tag {
                crate::squiggles::Tag::Shape { id, para } => json!({"shape": id, "para": para, "start": w.start, "word": w.word, "to": to}),
                crate::squiggles::Tag::Cell { id, row, col, para } => {
                    json!({"shape": id, "row": row, "col": col, "para": para, "start": w.start, "word": w.word, "to": to})
                }
                crate::squiggles::Tag::Notes { .. } => json!({}),
            };
            let _ = app.run("review.spellingChange", p);
            app.squiggles.menu_word = None;
            ui.close();
        }
    }
    if crate::widgets::named_icon_menu_item(ui, "check", tl!("Ignore All"), true).clicked() {
        app.squiggles.ignore(&w.word);
        app.squiggles.menu_word = None;
        ui.close();
    }
    if crate::widgets::named_icon_menu_item(ui, "spelling", tl!("Add to Dictionary"), true).clicked() {
        if let Err(e) = app.session.execute("review.addToDictionary", &json!({"word": w.word})) {
            app.set_status(e.to_string());
        }
        app.squiggles.menu_word = None;
        ui.close();
    }
    ui.separator();
}

fn text_items(app: &mut SlideApp, ui: &mut egui::Ui) {
    if crate::widgets::named_icon_menu_item(ui, "pilcrow", tl!("Paragraph…"), true).clicked() {
        app.dialog = Some(crate::dialogs::Dialog::new("paragraph"));
        ui.close();
    }
    for (pic, l, id) in [("bullets", "Bullets", "format.bullets"), ("numbering", "Numbering", "format.numbering")] {
        if crate::widgets::named_icon_menu_item(ui, pic, crate::i18n::t(l), crate::ribbon::enabled(app, id)).clicked() {
            let _ = app.run(id, json!({}));
            ui.close();
        }
    }
    if crate::widgets::named_icon_menu_item(ui, "link", tl!("Link…"), true).clicked() {
        app.dialog = Some(crate::dialogs::Dialog::new("hyperlink"));
        ui.close();
    }
    // On a link: its QR code (QR.1).
    if crate::dialogs::qr::link_at_selection(app).is_some() && crate::widgets::named_icon_menu_item(ui, "qrCode", tl!("Make QR Code"), true).clicked()
    {
        app.dialog = Some(crate::dialogs::qr::open(app));
        ui.close();
    }
    ui.separator();
    if crate::widgets::named_icon_menu_item(ui, "format", tl!("Format Shape…"), true).clicked() {
        let _ = app.run("view.pane", json!({"pane": "format"}));
        ui.close();
    }
}

fn shape_items(app: &mut SlideApp, ui: &mut egui::Ui) {
    if crate::widgets::named_icon_menu_item(ui, "pencil", tl!("Edit Text"), true).clicked() {
        let _ = app.run("text.edit", json!({}));
        ui.close();
    }
    if crate::ribbon::enabled(app, "shape.editPoints")
        && app.session.active().is_some_and(|d| d.selection.shapes.len() == 1 && d.selected_shapes().iter().all(|s| !s.is_line()))
        && crate::widgets::named_icon_menu_item(ui, "edit-shape", tl!("Edit Points"), true).clicked()
    {
        let _ = app.run("shape.editPoints", json!({"on": true}));
        ui.close();
    }
    if crate::widgets::named_icon_menu_item(ui, "fonts", tl!("Font…"), true).clicked() {
        let _ = app.run("format.fontDialog", json!({}));
        ui.close();
    }
    if crate::widgets::named_icon_menu_item(ui, "pilcrow", tl!("Paragraph…"), true).clicked() {
        let _ = app.run("format.paragraphDialog", json!({}));
        ui.close();
    }
    crate::widgets::picture_submenu(ui, "bring-to-front", tl!("Bring to Front"), |ui| {
        crate::ribbon::menu_item(app, ui, crate::icons::Icon::BringToFront, tl!("Bring to Front"), "arrange.bringToFront", json!({}));
        crate::ribbon::menu_item(app, ui, crate::icons::Icon::BringForward, tl!("Bring Forward"), "arrange.bringForward", json!({}));
    });
    crate::widgets::picture_submenu(ui, "send-to-back", tl!("Send to Back"), |ui| {
        crate::ribbon::menu_item(app, ui, crate::icons::Icon::SendToBack, tl!("Send to Back"), "arrange.sendToBack", json!({}));
        crate::ribbon::menu_item(app, ui, crate::icons::Icon::SendBackward, tl!("Send Backward"), "arrange.sendBackward", json!({}));
    });
    crate::widgets::picture_submenu(ui, "group", tl!("Group"), |ui| {
        crate::ribbon::menu_item(app, ui, crate::icons::Icon::Group, tl!("Group"), "arrange.group", json!({}));
        crate::ribbon::menu_item(app, ui, crate::icons::Icon::Ungroup, tl!("Ungroup"), "arrange.ungroup", json!({}));
    });
    let locked = app.session.active().is_some_and(|d| d.selected_shapes().iter().all(|s| s.locked));
    // Lock / Unlock with its padlock (owner, 2026-11-23).
    let (icon, label) = if locked { (crate::icons::Icon::Lock, tl!("Unlock")) } else { (crate::icons::Icon::Unlock, tl!("Lock")) };
    crate::ribbon::menu_item(app, ui, icon, label, "shape.lock", json!({"locked": !locked}));
    let picture =
        app.session.active().is_some_and(|d| d.selected_shapes().iter().any(|s| matches!(s.kind, deckcraft_model::ShapeKind::Picture { .. })));
    if picture && crate::widgets::named_icon_menu_item(ui, "change-picture", tl!("Change Picture…"), true).clicked() {
        let _ = app.run("app.changePictureDialog", json!({}));
        ui.close();
    }
    // Save as Picture, or Save Media as for a video or audio (owner, 2026-11-20).
    let media = app.session.active().is_some_and(|d| d.selected_shapes().iter().any(|s| matches!(s.kind, deckcraft_model::ShapeKind::Media(_))));
    if (picture || media)
        && crate::widgets::named_icon_menu_item(ui, "save", if picture { tl!("Save as Picture…") } else { tl!("Save Media as…") }, true).clicked()
    {
        if let Err(e) = app.run("app.saveMediaDialog", json!({})) {
            app.set_status(e.to_string());
        }
        ui.close();
    }
    if picture {
        crate::widgets::picture_submenu(ui, "compress-pictures", tl!("Compress Pictures…"), |ui| {
            crate::ribbon::picture_format::compress_menu(app, ui)
        });
    }
    if crate::widgets::named_icon_menu_item(ui, "link", tl!("Link…"), true).clicked() {
        app.dialog = Some(crate::dialogs::Dialog::new("hyperlink"));
        ui.close();
    }
    // On a link: its QR code (QR.1).
    if crate::dialogs::qr::link_at_selection(app).is_some() && crate::widgets::named_icon_menu_item(ui, "qrCode", tl!("Make QR Code"), true).clicked()
    {
        app.dialog = Some(crate::dialogs::qr::open(app));
        ui.close();
    }
    if crate::widgets::named_icon_menu_item(ui, "alt-text", tl!("Edit Alt Text…"), true).clicked() {
        app.dialog = Some(crate::dialogs::Dialog::new("altText"));
        ui.close();
    }
    if crate::widgets::named_icon_menu_item(ui, "setDefault", tl!("Set as Default Shape"), true).clicked() {
        let _ = app.run("shape.setDefault", json!({}));
        ui.close();
    }
    if crate::widgets::named_icon_menu_item(ui, "size", tl!("Size and Position…"), true).clicked() {
        let _ = app.run("shape.sizePosition", json!({}));
        ui.close();
    }
    if crate::widgets::named_icon_menu_item(ui, "format", tl!("Format Shape…"), true).clicked() {
        let _ = app.run("view.pane", json!({"pane": "format"}));
        ui.close();
    }
}

fn slide_items(app: &mut SlideApp, ui: &mut egui::Ui) {
    crate::widgets::picture_submenu(ui, "layout", tl!("Layout"), |ui| {
        let layouts: Vec<(String, u32)> = app
            .session
            .active()
            .and_then(|d| d.doc.masters.first().map(|m| m.layouts.iter().map(|l| (l.name.clone(), l.id.0)).collect()))
            .unwrap_or_default();
        for (n, id) in layouts {
            if ui.button(n).clicked() {
                let _ = app.run("slide.layout", json!({"layout": id}));
                ui.close();
            }
        }
    });
    crate::widgets::picture_submenu(ui, "gridlines", tl!("Grid and Guides"), |ui| {
        let mut on = app.ui.guides;
        if ui.checkbox(&mut on, tl!("Guides")).clicked() {
            let _ = app.run("view.guides", json!({"on": on}));
        }
        for (label, vertical) in [("Add Vertical Guide", true), ("Add Horizontal Guide", false)] {
            let pic = if vertical { "ruler-vertical" } else { "ruler-horizontal" };
            if crate::widgets::named_icon_menu_item(ui, pic, crate::i18n::t(label), true).clicked() {
                let _ = app.run("guide.add", json!({"vertical": vertical}));
                let _ = app.run("view.guides", json!({"on": true}));
                ui.close();
            }
        }
    });
    if crate::widgets::named_icon_menu_item(ui, "reset-slide", tl!("Reset Slide"), true).clicked() {
        let _ = app.run("slide.reset", json!({}));
        ui.close();
    }
    if crate::widgets::named_icon_menu_item(ui, "format-background", tl!("Format Background…"), true).clicked() {
        let _ = app.run("view.pane", json!({"pane": "background"}));
        ui.close();
    }
    if crate::widgets::named_icon_menu_item(ui, "new-comment", tl!("New Comment"), true).clicked() {
        app.dialog = Some(crate::dialogs::Dialog::new("comment"));
        ui.close();
    }
}
