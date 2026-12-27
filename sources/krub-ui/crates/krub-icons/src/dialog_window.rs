//! The window of a dialog (owner, 2026-12-24): the same rounded sheet of glass as File's windows,
//! with a round ✕ and the dialog's name in its header. The apps still make the `egui::Window`, so
//! where a dialog opens, how it is dragged and how its size follows what is in it stay as they
//! are; [`show`] draws the frame and the header, and [`crate::dialog`] what is under them.

use egui::{Align, Context, Frame, Id, Layout, Margin, Rect, Ui, UiBuilder, Vec2, vec2};
use krub_glass::HEADER_H;

use crate::file_panel as parts;
use crate::file_windows::Look;
use crate::kit;

/// The header's words, translated.
pub struct Head<'a> {
    pub title: &'a str,
    /// The name of ✕.
    pub close: &'a str,
}

/// How large the window is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    /// As what is in it (an `egui::Window` that is not resizable).
    Content,
    /// The same, but the whole window no higher than this: what is under the header scrolls.
    Scroll(f32),
    /// As it was dragged (a resizable `egui::Window`): what is in it fills it.
    Window,
}

/// What came of a frame.
pub struct Shown<R> {
    /// ✕ was pressed.
    pub closed: bool,
    pub inner: R,
    pub rect: Rect,
    /// A press on the app behind a [`modal`], which closes one that asks nothing.
    pub outside: bool,
}

/// The ✕, the gaps beside the title and the header's own margins.
const HEAD_ROOM: f32 = 12.0 + 32.0 + 9.0 + 4.0 + 9.0 + 16.0;

/// Draw `window` in this frame, with `add` under the header. Call it before the glass's `finish`.
pub fn show<R>(
    ctx: &Context,
    window: egui::Window<'_>,
    id: Id,
    look: &Look,
    head: &Head,
    fit: Fit,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<Shown<R>> {
    let shown = window.title_bar(false).frame(Frame::NONE).show(ctx, |ui| // The window itself has the title as its name.
        sheet(ui, id, look, head, fit, false, add))?;
    let rect = shown.response.rect;
    let (closed, body_width, inner) = shown.inner?;
    remember(ctx, id, rect.size(), body_width);
    Some(Shown { closed, outside: false, inner, rect })
}

/// The same window in the middle of the app's, over everything, which takes no presses meanwhile.
/// `closed` also when Escape is pressed.
pub fn modal<R>(ctx: &Context, id: Id, look: &Look, head: &Head, add: impl FnOnce(&mut Ui) -> R) -> Shown<R> {
    let shown = egui::Modal::new(id).frame(Frame::NONE).show(ctx, |ui| {
        let out = sheet(ui, id, look, head, Fit::Content, true, add);
        (out, ui.min_rect())
    });
    let ((closed, body_width, inner), rect) = shown.inner;
    remember(ctx, id, rect.size(), body_width);
    Shown { closed: closed || escaped(ctx, shown.is_top_modal, shown.any_popup_open), outside: shown.backdrop_response.clicked(), inner, rect }
}

fn escaped(ctx: &Context, top: bool, popup: bool) -> bool {
    top && !popup && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

fn size_key(id: Id) -> Id {
    id.with("krub dialog size")
}

/// Keep the window's size and the width under its header for the next frame, which draws what is
/// behind before what is in it.
fn remember(ctx: &Context, id: Id, size: Vec2, body_width: f32) {
    let known: Option<(Vec2, f32)> = ctx.data(|d| d.get_temp(size_key(id)));
    if known.is_none_or(|(old, width)| (old - size).abs().max_elem() > 0.5 || (width - body_width).abs() > 0.5) {
        ctx.data_mut(|d| d.insert_temp(size_key(id), (size, body_width)));
        ctx.request_repaint();
    }
}

/// The glass, the header and `add` under it, at the start of `ui`. Returns whether ✕ was pressed
/// and the width under the header.
fn sheet<R>(ui: &mut Ui, id: Id, look: &Look, head: &Head, fit: Fit, named: bool, add: impl FnOnce(&mut Ui) -> R) -> (bool, f32, R) {
    let known: Option<(Vec2, f32)> = ui.data(|d| d.get_temp(size_key(id)));
    let at = ui.max_rect().min;
    if let Some((size, _)) = known
        && !ui.is_sizing_pass()
    {
        // `egui::Window` cuts what is in it at its edges, where the shadow only begins.
        let clip = ui.clip_rect();
        ui.set_clip_rect(ui.ctx().content_rect());
        look.glass.sheet(ui, Rect::from_min_size(at, size), ui.visuals().dark_mode, look.opacity);
        ui.set_clip_rect(clip);
    }
    let spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 0.0;
    let title = ui.painter().layout_no_wrap(head.title.to_owned(), look.title.clone(), kit::Colors::of(ui).text);
    let width = if fit == Fit::Window { ui.available_width() } else { known.map_or(0.0, |(_, body)| body).max(title.size().x + HEAD_ROOM) };
    let (header, _) = ui.allocate_exact_size(vec2(width, HEADER_H), egui::Sense::hover());
    let inside = UiBuilder::new().max_rect(header.shrink2(vec2(12.0, 0.0))).layout(Layout::left_to_right(Align::Center));
    let closed = kit::draw_on_glass(&mut ui.new_child(inside), |ui| parts::title_head(ui, head.title, head.close, &look.title, named));
    krub_glass::header_line(ui, header);

    let body = |ui: &mut Ui| {
        Frame::NONE.show(ui, |ui| {
            ui.spacing_mut().item_spacing = spacing;
            // The sheet has no margin of its own, so `dialog::rim` makes all of it.
            ui.spacing_mut().window_margin = Margin::ZERO;
            kit::draw_on_glass(ui, add)
        })
    };
    let body = match fit {
        Fit::Scroll(most) => egui::ScrollArea::vertical().max_height((most - HEADER_H).max(80.0)).show(ui, body).inner,
        Fit::Content | Fit::Window => body(ui),
    };
    (closed, body.response.rect.width(), body.inner)
}

#[cfg(test)]
mod tests {
    use egui::{Pos2, RawInput, pos2};

    use super::*;

    const SCREEN: Rect = Rect { min: Pos2::ZERO, max: pos2(1000.0, 700.0) };

    /// A dialog holding `size`, after a few frames with `events` in the last one.
    fn frames(ctx: &Context, title: &str, size: Vec2, fit: Fit, events: Vec<egui::Event>) -> Shown<Rect> {
        let look = Look::still();
        let mut last = None;
        for i in 0..5 {
            let input = RawInput { screen_rect: Some(SCREEN), events: if i == 4 { events.clone() } else { Vec::new() }, ..Default::default() };
            ctx.begin_pass(input);
            let id = Id::NULL.with("a dialog");
            let window = egui::Window::new(title).id(id).resizable(false).collapsible(false).fixed_pos(pos2(100.0, 50.0));
            let head = Head { title, close: "Close" };
            last = show(ctx, window, id, &look, &head, fit, |ui| crate::dialog::rim(ui, |ui| ui.allocate_exact_size(size, egui::Sense::hover()).0));
            ctx.end_pass().textures_delta.clear();
        }
        last.unwrap()
    }

    #[test]
    fn the_sheet_is_as_large_as_its_content_and_its_title() {
        let ctx = Context::default();
        let shown = frames(&ctx, "Go to", vec2(300.0, 120.0), Fit::Content, Vec::new());
        let rim = crate::dialog::RIM;
        assert!((shown.rect.size() - vec2(300.0 + 2.0 * rim, HEADER_H + 120.0 + 2.0 * rim)).abs().max_elem() < 2.0, "{:?}", shown.rect);
        assert!(shown.rect.expand(0.5).contains_rect(shown.inner) && shown.inner.min.y > shown.rect.min.y + HEADER_H);
        // It gets smaller again with what is in it.
        assert!(frames(&ctx, "Go to", vec2(200.0, 60.0), Fit::Content, Vec::new()).rect.width() < shown.rect.width());
        // A long name is not cut by a narrow dialog.
        let long = "A dialog with a much longer name than what is in it";
        assert!(frames(&Context::default(), long, vec2(80.0, 60.0), Fit::Content, Vec::new()).rect.width() > 300.0);
    }

    #[test]
    fn a_dialog_too_tall_for_the_window_scrolls_under_its_header() {
        let shown = frames(&Context::default(), "Options", vec2(300.0, 2000.0), Fit::Scroll(400.0), Vec::new());
        assert!(shown.rect.height() <= 401.0, "{:?}", shown.rect);
    }

    #[test]
    fn its_cross_closes_it() {
        let ctx = Context::default();
        let rect = frames(&ctx, "Go to", vec2(300.0, 120.0), Fit::Content, Vec::new()).rect;
        let pos = rect.min + vec2(28.0, HEADER_H / 2.0);
        let press = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        assert!(!frames(&ctx, "Go to", vec2(300.0, 120.0), Fit::Content, vec![egui::Event::PointerMoved(pos), press(true)]).closed);
        assert!(frames(&ctx, "Go to", vec2(300.0, 120.0), Fit::Content, vec![press(false)]).closed);
    }

    #[test]
    fn a_modal_lies_in_the_middle_and_escape_closes_it() {
        let ctx = Context::default();
        let mut last = None;
        for i in 0..5 {
            let key = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
            let events = if i == 4 { vec![key] } else { Vec::new() };
            ctx.begin_pass(RawInput { screen_rect: Some(SCREEN), events, ..Default::default() });
            let head = Head { title: "Colours", close: "Close" };
            let shown =
                modal(&ctx, Id::NULL.with("a modal"), &Look::still(), &head, |ui| ui.allocate_exact_size(vec2(300.0, 200.0), egui::Sense::hover()).0);
            ctx.end_pass().textures_delta.clear();
            assert_eq!(shown.closed, i == 4);
            last = Some(shown);
        }
        let shown = last.unwrap();
        assert!((shown.rect.size() - vec2(300.0, 200.0 + HEADER_H)).abs().max_elem() < 1.0, "{:?}", shown.rect);
        assert!((shown.rect.center() - SCREEN.center()).abs().max_elem() < 1.0, "{:?}", shown.rect);
    }
}
