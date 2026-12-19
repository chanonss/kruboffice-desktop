//! In-place editing of a text box's, WordArt's or shape's text. The draft becomes one undoable
//! engine command. The draft is shown in the object's own font, size, colour and alignment.

use egui::{Color32, FontId, Key, Modifiers, Rect, TextEdit};
use gridcraft_engine::{
    Mode,
    model::{ShapeKind, ShapeTextAlign},
};
use serde_json::json;

use crate::{SheetApp, grid::Geo, theme};

#[derive(Clone, Debug)]
pub struct EditState {
    pub id: u32,
    pub text: String,
    uid: u64,
    sheet: usize,
    original: String,
    request_focus: bool,
    rect: Option<Rect>,
}

/// Returns the stable id for the text-box editor.
pub(crate) fn editor_id() -> egui::Id {
    egui::Id::unique("gridcraft.text_box_editor")
}

impl SheetApp {
    pub fn begin_text_box_edit(&mut self, id: u32) -> bool {
        if !self.commit_edit(0, 0, false, false) {
            return false;
        }
        if let Err(e) = self.commit_text_box_edit() {
            self.message = Some(("Text Box".into(), crate::clean_error(&e)));
            return false;
        }
        let Some(d) = self.session.active() else { return false };
        let Some(sh) = d.wb.active() else { return false };
        let Some(shape) = sh.shapes.iter().find(|s| s.id == id && s.kind.holds_text()) else {
            return false;
        };
        // shape.setText refuses edits on a protected sheet; don't open an editor that can't commit.
        if sh.is_protected() {
            self.message = Some(("Text Box".into(), "The cell or chart you're trying to change is on a protected sheet.".into()));
            return false;
        }
        self.text_box_editor = Some(EditState {
            id,
            text: shape.text.clone(),
            uid: d.uid,
            sheet: d.wb.active_sheet(),
            original: shape.text.clone(),
            request_focus: true,
            rect: None,
        });
        self.selected_object = Some(gridcraft_engine::model::ObjRef::new(gridcraft_engine::model::ObjKind::Shape, id));
        self.grid.drag = crate::grid::Drag::None;
        self.grid.drag_select = false;
        self.session.mode = Mode::Edit;
        true
    }

    pub fn commit_text_box_edit(&mut self) -> Result<(), String> {
        let Some(ed) = self.text_box_editor.take() else { return Ok(()) };
        let result = if self.view_key() != Some((ed.uid, ed.sheet)) {
            Err("The text box's worksheet is no longer active.".into())
        } else if ed.text == ed.original {
            Ok(())
        } else {
            // Call the engine directly: app.run flushes this draft before saving/switching.
            self.session.run("shape.setText", json!({"id": ed.id, "text": ed.text})).map(|_| ())
        };
        match result {
            Ok(()) => {
                self.session.mode = Mode::Ready;
                self.after_engine();
                Ok(())
            }
            Err(e) => {
                self.text_box_editor = Some(ed);
                Err(e)
            }
        }
    }

    pub fn cancel_text_box_edit(&mut self) {
        self.text_box_editor = None;
        self.session.mode = Mode::Ready;
    }

    /// Typing with a text box or shape selected (not yet open for typing) adds the text to it, as
    /// in Excel, instead of starting an edit of the active cell behind it. False when no such
    /// object is selected or it cannot be edited.
    pub(crate) fn type_into_selected_shape(&mut self) -> bool {
        let Some(id) = self.selected_text_shape().map(|s| s.id) else { return false };
        // The editor opens this frame with the keyboard and the caret after the text, and takes
        // this same text event itself.
        self.text_box_editor.is_none() && self.begin_text_box_edit(id)
    }

    /// The selected text box, WordArt or shape that holds text, on the active sheet.
    pub(crate) fn selected_text_shape(&self) -> Option<&gridcraft_engine::model::Shape> {
        let o = self.selected_object.filter(|o| o.kind == gridcraft_engine::model::ObjKind::Shape)?;
        self.session.active()?.wb.active()?.shapes.iter().find(|s| s.id == o.id && s.kind.holds_text())
    }

    /// Home › Font (font, size, bigger/smaller, bold, italic, colour) and Home › Alignment (left,
    /// centre, right, top, middle, bottom) with a text box or shape selected format its text, not
    /// the cells under it. `None` when the command is not one of
    /// those, names a range, or no such object is selected.
    pub(crate) fn run_shape_font_command(&mut self, id: &str, p: &serde_json::Value) -> Option<Result<serde_json::Value, String>> {
        if p.get("range").is_some() {
            return None;
        }
        let shape = self.selected_text_shape()?;
        let (shape_id, bold, italic) = (shape.id, shape.format.bold, shape.format.italic);
        let flip = |cur: bool| p.get("on").and_then(serde_json::Value::as_bool).unwrap_or(!cur);
        let params = match id {
            "home.fontName" => json!({"id": shape_id, "font": p.get("name")?}),
            "home.fontSize" => json!({"id": shape_id, "fontSize": p.get("size")?}),
            "home.increaseFontSize" => json!({"id": shape_id, "step": "up"}),
            "home.decreaseFontSize" => json!({"id": shape_id, "step": "down"}),
            "home.bold" => json!({"id": shape_id, "bold": flip(bold)}),
            "home.italic" => json!({"id": shape_id, "italic": flip(italic)}),
            "home.fontColor" => json!({"id": shape_id, "color": p.get("color")?}),
            // Home › Alignment lines the text up inside the box (feedback 2026-12-16: it moved
            // the cells under the box instead).
            "home.alignLeft" => json!({"id": shape_id, "align": "left"}),
            "home.alignCenter" => json!({"id": shape_id, "align": "center"}),
            "home.alignRight" => json!({"id": shape_id, "align": "right"}),
            "home.alignTop" => json!({"id": shape_id, "anchor": "top"}),
            "home.alignMiddle" => json!({"id": shape_id, "anchor": "middle"}),
            "home.alignBottom" => json!({"id": shape_id, "anchor": "bottom"}),
            _ => return None,
        };
        // A draft still open (a key tip pressed while typing) is kept first.
        if let Err(e) = self.commit_text_box_edit() {
            return Some(Err(e));
        }
        let r = self.session.run("shape.textFormat", params);
        self.after_engine();
        Some(r)
    }

    pub(crate) fn editing_text_box(&self, id: u32) -> bool {
        self.text_box_editor.as_ref().is_some_and(|ed| ed.id == id && self.view_key() == Some((ed.uid, ed.sheet)))
    }
}

/// Resolve outside clicks before the ribbon/tabs can save or switch the workbook.
pub(crate) fn before_ui(app: &mut SheetApp, ctx: &egui::Context) {
    let Some(ed) = &app.text_box_editor else { return };
    // Esc ends typing and keeps the text, with the box still selected, as in Excel (owner,
    // 2026-11-28: Esc used to throw away what was just typed). Undo takes the text back.
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        match app.commit_text_box_edit() {
            Ok(()) => ctx.memory_mut(|m| m.surrender_focus(editor_id())),
            Err(e) => app.message = Some(("Text Box".into(), crate::clean_error(&e))),
        }
        return;
    }
    let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| ed.rect.is_none_or(|r| !r.contains(p))));
    if outside {
        match app.commit_text_box_edit() {
            Ok(()) => ctx.memory_mut(|m| m.surrender_focus(editor_id())),
            Err(e) => app.message = Some(("Text Box".into(), crate::clean_error(&e))),
        }
    }
}

pub(crate) fn contains_pointer(app: &SheetApp, ctx: &egui::Context) -> bool {
    app.text_box_editor.as_ref().and_then(|ed| ed.rect).is_some_and(|r| ctx.input(|i| i.pointer.hover_pos().is_some_and(|p| r.contains(p))))
}

/// Draws the text-box editor with focus/caret state, save shortcuts, scrolling/clipping, and clears editing mode when the shape is gone.
pub(crate) fn show(app: &mut SheetApp, ui: &mut egui::Ui, geo: &Geo, sh: &gridcraft_engine::model::Sheet) {
    let Some(mut ed) = app.text_box_editor.take() else { return };
    if app.view_key() != Some((ed.uid, ed.sheet)) {
        app.text_box_editor = Some(ed);
        return;
    }
    let Some(shape) = sh.shapes.iter().find(|s| s.id == ed.id && s.kind.holds_text()) else {
        app.session.mode = Mode::Ready;
        return;
    };
    let save = ui.input_mut(|i| {
        if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            Some("file.saveAs")
        } else if i.consume_key(Modifiers::COMMAND, Key::S) {
            Some("file.save")
        } else {
            None
        }
    });
    let rect = geo.mirror_rect(crate::chartview::anchor_rect(geo, sh, &shape.anchor).shrink(4.0).intersect(geo.cells));
    if !rect.is_positive() {
        ed.rect = None;
        app.text_box_editor = Some(ed);
        if let Some(command) = save {
            app.run_or_alert(command, json!({}));
        }
        return;
    }
    ed.rect = Some(rect);
    let id = editor_id();
    // A new editing session starts with the caret after the text and none of the previous box's
    // caret or undo history. It has the keyboard from this frame on, so a key typed straight after
    // the double-click that opened it is not lost.
    let caret_at_end = |ctx: &egui::Context, text: &str| {
        let mut state = egui::text_edit::TextEditState::default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(text.chars().count()))));
        state.store(ctx, id);
    };
    let opening = ed.request_focus;
    if opening {
        caret_at_end(ui.ctx(), &ed.text);
        ui.memory_mut(|m| m.request_focus(id));
    }
    // A Thai vowel, tone mark or การันต์ typed on a consonant that has one replaces it (THAIMARK.1).
    let _ = crate::thai_marks_input::apply(ui.ctx(), id, &mut ed.text);
    // The object's own face, size (kept between 8 and 200 px at 100% so the box stays usable),
    // colour and alignment, so the draft looks like the result.
    let (font, color) = app.session.active().map_or((FontId::new(14.0 * geo.z, egui::FontFamily::Name(theme::CELL.into())), Color32::BLACK), |d| {
        let (px, family) = crate::chartview::shape_text_font(&d.wb, shape, 1.0);
        (FontId::new(px.clamp(8.0, 200.0) * geo.z, family), crate::chartview::shape_text_color(&d.wb, shape))
    });
    let align = match shape.format.align {
        Some(ShapeTextAlign::Left) => egui::Align::LEFT,
        Some(ShapeTextAlign::Center) => egui::Align::Center,
        Some(ShapeTextAlign::Right) => egui::Align::RIGHT,
        None if matches!(shape.kind, ShapeKind::TextBox | ShapeKind::WordArt) => egui::Align::LEFT,
        None => egui::Align::Center,
    };
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect));
    child.set_clip_rect(rect);
    egui::ScrollArea::vertical().id_salt(id).max_height(rect.height()).auto_shrink([false, false]).show(&mut child, |ui| {
        let response = ui
            .add(
                TextEdit::multiline(&mut ed.text)
                    .id(id)
                    .font(font)
                    .text_color(color)
                    .align(egui::Align2([align, egui::Align::TOP]))
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .desired_width(rect.width())
                    .desired_rows(1)
                    // shape.setText's limit (a cell's).
                    .char_limit(32_767)
                    .min_size(rect.size())
                    .lock_focus(true),
            )
            .accessible_name(app.ui.language.tr("Text Box"));
        if opening {
            response.request_focus();
            ed.request_focus = false;
            // The double-click that opened the box also reached the editor, which selects the
            // word under it: typing would then replace it. Put the caret back after the text.
            caret_at_end(ui.ctx(), &ed.text);
        }
    });
    app.text_box_editor = Some(ed);
    if let Some(command) = save {
        app.run_or_alert(command, json!({}));
    }
}
