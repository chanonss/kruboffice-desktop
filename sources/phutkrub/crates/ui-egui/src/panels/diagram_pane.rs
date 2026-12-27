//! The Diagram pane (owner, 2026-12-22): [`krub_icons::diagram_pane`], shared with KhianKrub: Layout
//! and Style (the former SmartArt Design tab) and Text (the former Text Pane).

use deckcraft_engine::cmd::smartart::{COLORS, LAYOUTS, STYLES, sample_colors, selected};
use deckcraft_model::{Diagram, ShapeId};
use egui::{Color32, Rect, Ui};
use krub_icons::diagram_pane::{Act, Outline, Tab, gallery, section, swatches, tabs, tiles};
use krub_icons::kit;
use serde_json::{Value, json};

use super::rows::{command, menu, shown};
use super::shape_pane::{arrange_sections, unlocked_by_banner};
use super::{SlideApp, run, scheme};
use crate::ribbon::smartart_gallery;

pub(crate) fn diagram_pane(app: &mut SlideApp, ui: &mut Ui) {
    let Some((id, d)) = app.session.active().and_then(selected) else {
        kit::caption(ui, tl!("Select a Diagram graphic to edit its text."));
        return;
    };
    match tabs(ui, &|s| tl!(s).to_string()) {
        Tab::Layout => layout_tab(app, ui, id, &d),
        Tab::Text => text_tab(app, ui, id, &d),
    }
}

/// Paints the diagram drawn as `look` (its layout, style and colours) in the middle of `r`.
fn paint(app: &mut SlideApp, ui: &Ui, r: Rect, look: (&str, &str, &str)) {
    let Some(st) = app.session.active() else { return };
    let Some(tex) = app.textures.smartart(ui.ctx(), &st.doc, st.selection.slide, look, None, 192) else { return };
    kit::picture(ui, r, &tex);
}

/// The place of `current` among `items`; the first one while it has none.
fn place(items: &[(&str, &str)], current: &str) -> Option<usize> {
    if current.is_empty() { Some(0) } else { items.iter().position(|(k, _)| *k == current) }
}

fn layout_tab(app: &mut SlideApp, ui: &mut Ui, id: ShapeId, d: &Diagram) {
    let sh = app.session.active().and_then(|st| st.shape(id)).cloned();
    if let Some(sh) = &sh {
        unlocked_by_banner(app, ui, sh.locked);
    }
    let gid = json!({"id": id.0});
    section(ui, "layouts", tl!("Layouts"), |ui| {
        let names: Vec<String> = LAYOUTS.iter().map(|(_, l)| tl!(l).to_string()).collect();
        let current = LAYOUTS.iter().position(|(k, _)| *k == d.kind);
        let (picked, more) = gallery(ui, &names, current, ("layout", tl!("More Layouts")), &mut |ui, r, i| {
            if let Some((k, _)) = LAYOUTS.get(i) {
                paint(app, ui, r, (k, &d.style, &d.colors));
            }
        });
        if let Some((k, _)) = picked.and_then(|i| LAYOUTS.get(i)) {
            run(app, "smartArt.layout", json!({"id": id.0, "kind": k}));
        }
        if let Some(more) = more {
            egui::Popup::menu(&more)
                .show(|ui| smartart_gallery(app, ui, "smartArt.layout", gid.clone(), &d.kind, (&d.style, &d.colors), Some(&d.nodes)));
        }
    });
    section(ui, "colors", tl!("Colors"), |ui| {
        let sc = scheme(app);
        let names: Vec<String> = COLORS.iter().map(|(_, l)| tl!(l).to_string()).collect();
        let current = place(&COLORS, &d.colors);
        let mut draw = |ui: &Ui, r: Rect, i: usize| {
            if let Some((k, _)) = COLORS.get(i) {
                let colors: Vec<Color32> = sample_colors(k).iter().map(|c| shown(c, &sc)).collect();
                swatches(ui, r, &colors);
            }
        };
        let (mut picked, more) = gallery(ui, &names, current, ("palette", tl!("More Colors")), &mut draw);
        if let Some(more) = more {
            egui::Popup::menu(&more).width(360.0).show(|ui| {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    let all: Vec<(usize, String)> = names.iter().cloned().enumerate().collect();
                    if let Some(i) = tiles(ui, 3, &all, current, &mut draw) {
                        picked = Some(i);
                        ui.close();
                    }
                });
            });
        }
        if let Some((k, _)) = picked.and_then(|i| COLORS.get(i)) {
            run(app, "smartArt.colors", json!({"id": id.0, "colors": k}));
        }
    });
    section(ui, "styles", tl!("Diagram Styles"), |ui| {
        let all: Vec<(usize, String)> = STYLES.iter().map(|(_, l)| tl!(l).to_string()).enumerate().collect();
        let picked = tiles(ui, 3, &all, place(&STYLES, &d.style), &mut |ui, r, i| {
            if let Some((k, _)) = STYLES.get(i) {
                paint(app, ui, r, (&d.kind, k, &d.colors));
            }
        });
        if let Some((k, _)) = picked.and_then(|i| STYLES.get(i)) {
            run(app, "smartArt.style", json!({"id": id.0, "style": k}));
        }
    });
    section(ui, "convert", tl!("Convert"), |ui| {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            for (icon, label, cmd) in [("fontcolor", "Convert to Text", "smartArt.toText"), ("shapes", "Convert to Shapes", "smartArt.toShapes")] {
                command(app, ui, icon, label, w, cmd, gid.clone());
            }
        });
    });
    if let Some(sh) = sh {
        arrange_sections(app, ui, sh);
    }
}

/// One line per node. A changed line goes into the diagram when the keyboard leaves it (one undo
/// step), and before anything that moves the lines.
fn text_tab(app: &mut SlideApp, ui: &mut Ui, id: ShapeId, d: &Diagram) {
    let texts: Vec<String> = d.nodes.iter().map(|n| n.text.clone()).collect();
    let typing = ui.ctx().memory(|m| m.focused().is_some()) || app.ui.smartart_focus.is_some();
    if app.ui.smartart_drafts.0 != id.0 || app.ui.smartart_drafts.1.len() != texts.len() || !typing {
        app.ui.smartart_drafts = (id.0, texts.clone());
    }
    section(ui, "items", tl!("Items"), |ui| {
        let mut drafts = std::mem::take(&mut app.ui.smartart_drafts.1);
        let levels: Vec<u8> = d.nodes.iter().map(|n| n.level).collect();
        let mut current = Some(app.ui.smartart_row);
        let outline = Outline {
            key: u64::from(id.0),
            texts: &mut drafts,
            levels: &levels,
            focus: &mut app.ui.smartart_focus,
            current: &mut current,
            can_add: true,
        };
        let out = outline.show(ui, &|s| tl!(s).to_string());
        app.ui.smartart_row = current.unwrap_or(0);
        for (i, (draft, text)) in drafts.iter().zip(&texts).enumerate() {
            if draft != text && (out.left == Some(i) || out.act.is_some()) {
                run(app, "smartArt.setNodes", json!({"id": id.0, "index": i, "text": draft}));
            }
        }
        app.ui.smartart_drafts.1 = drafts;
        if let Some(act) = out.act {
            let (cmd, p, next) = match act {
                Act::Add(i) => ("smartArt.addNode", json!({"id": id.0, "index": i, "position": "after"}), i + 1),
                Act::Remove(i) => ("smartArt.removeNode", json!({"id": id.0, "index": i}), i.saturating_sub(1)),
                Act::Promote(i) => ("smartArt.promote", json!({"id": id.0, "index": i}), i),
                Act::Demote(i) => ("smartArt.demote", json!({"id": id.0, "index": i}), i),
            };
            edit(app, cmd, p, next);
        }
        let n = d.nodes.len();
        let at = if n == 0 { Value::Null } else { json!(app.ui.smartart_row.min(n - 1)) };
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            menu(ui, "addShape", "Add Shape", w, true, |ui| {
                for (label, pos) in [
                    ("Add Shape After", "after"),
                    ("Add Shape Before", "before"),
                    ("Add Shape Above", "above"),
                    ("Add Shape Below", "below"),
                    ("Add Assistant", "assistant"),
                ] {
                    if kit::list_row(ui, tl!(label), None, false).clicked() {
                        edit(app, "smartArt.addNode", json!({"id": id.0, "index": at, "position": pos}), 0);
                        ui.close();
                    }
                }
            });
            let pictures = d.kind.starts_with("picture") && n > 0;
            let insert = ui.add_enabled(pictures, |ui: &mut Ui| kit::Pill::new(tl!("Insert Picture")).icon("picture").width(w).show(ui));
            if insert.on_hover_text(tl!("Put a picture in the selected node's picture placeholder")).clicked() {
                run(app, "app.smartArtPictureDialog", json!({"id": id.0, "index": at}));
            }
        });
    });
}

/// Runs `cmd`, which changes the lines, and puts the keyboard in the line it says, or in `next`.
fn edit(app: &mut SlideApp, cmd: &str, p: Value, next: usize) {
    if let Ok(r) = app.run(cmd, p) {
        let row = r.get("index").and_then(Value::as_u64).and_then(|v| usize::try_from(v).ok()).unwrap_or(next);
        app.ui.smartart_row = row;
        app.ui.smartart_drafts.0 = 0;
        app.ui.smartart_focus = Some(row);
    }
}
