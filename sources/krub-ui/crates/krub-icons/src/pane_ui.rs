//! Pieces every KrubOffice side pane is built from (owner, 2026-11-18, draft B): a segmented
//! control that splits a pane with many settings into sub-panels, and section headings that fold
//! their section. Both keep their state in egui's memory, so a pane opens
//! on the sub-panel and folds the person left it with.
//!
//! The apps run different egui versions, so this uses only what they share.

use egui::{FontId, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::kit::Colors;

/// An id from `source`, for [`segmented`] and [`section`]. egui 0.37 (KhitKrub, PhutKrub)
/// deprecates `Id::new`, and 0.36 (KhianKrub) has nothing in its place, so the one call that
/// works in both lives here.
#[allow(deprecated)]
pub fn id(source: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::new(source)
}

/// One slot of a [`segmented`] control: an icon id (see [`crate::paint_named`]) and its label.
pub struct Segment<'a> {
    pub icon: &'a str,
    pub label: String,
}

/// Height of a [`segmented`] control: icon, label and padding.
pub const SEGMENTED_H: f32 = 44.0;
/// Height of a [`section`] heading bar.
pub const HEADING_H: f32 = 22.0;
/// Space between rows inside a section (the grids' vertical spacing).
pub const ROW_GAP: f32 = 6.0;
/// Width of the label column, so the boxes of every section line up.
pub const LABEL_W: f32 = crate::kit::LABEL_W;

/// A row of equal slots in one frame; returns the selected slot's index. The choice is kept
/// under `id` (persisted), `default` until the person picks one. Every slot is the same width,
/// whatever its label, and labels stay on one line.
pub fn segmented(ui: &mut Ui, id: egui::Id, segments: &[Segment], default: usize) -> usize {
    let mut selected = ui.data_mut(|d| *d.get_persisted_mut_or(id, default));
    if segmented_at(ui, id, segments, &mut selected) {
        ui.data_mut(|d| d.insert_persisted(id, selected));
    }
    selected
}

/// [`segmented`] with the choice kept by the caller in `selected` (clamped to the slots);
/// `true` when the person picked a slot this frame.
pub fn segmented_at(ui: &mut Ui, id: egui::Id, segments: &[Segment], selected: &mut usize) -> bool {
    let n = segments.len();
    if n == 0 {
        *selected = 0;
        return false;
    }
    *selected = (*selected).min(n - 1);
    let width = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, SEGMENTED_H), Sense::hover());
    let c = Colors::of(ui);
    ui.painter().rect_filled(rect, egui::CornerRadius::same(14), c.track);

    let (pad, gap) = (3.0, 2.0);
    let slot_w = ((rect.width() - pad * 2.0 - gap * (n.saturating_sub(1) as f32)) / n as f32).max(1.0);
    let slot_h = (rect.height() - pad * 2.0).max(1.0);
    let slot_r = egui::CornerRadius::same(11);
    let mut picked = None;
    for (i, seg) in segments.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + pad + (slot_w + gap) * i as f32, rect.top() + pad), vec2(slot_w, slot_h));
        let resp = ui.interact(r, id.with(i), Sense::click());
        let on = i == *selected;
        if on {
            ui.painter().rect(r, slot_r, c.gold, Stroke::new(1.0, c.gold_border), egui::StrokeKind::Inside);
        } else if resp.hovered() || resp.has_focus() {
            ui.painter().rect_stroke(r, slot_r, Stroke::new(1.0, c.gold_border), egui::StrokeKind::Inside);
        }
        let color = if on { c.text } else { c.muted };
        let icon = Rect::from_center_size(pos2(r.center().x, r.top() + 12.0), vec2(16.0, 16.0));
        crate::paint_named(ui.painter(), icon, seg.icon, if on { c.icon } else { c.muted }, false, false);
        // The label is a real label (what assistive technology reads for the slot), placed
        // centred under the icon: a little smaller when it is long, then cut at the slot's edges.
        let font = FontId::proportional(crate::kit::fit_size(ui, &seg.label, 10.5, r.width() - 8.0));
        let size = ui.painter().layout_no_wrap(seg.label.clone(), font.clone(), color).size();
        let w = size.x.min(r.width() - 4.0);
        let at = Rect::from_min_size(pos2(r.center().x - w / 2.0, r.bottom() - 3.0 - size.y), vec2(w, size.y));
        let mut rich = egui::RichText::new(seg.label.clone()).font(font).color(color);
        if on {
            rich = rich.strong();
        }
        let label = ui.put(at, egui::Label::new(rich).selectable(false).truncate());
        let _ = resp.clone().labelled_by(label.id);
        if resp.clicked() || label.clicked() {
            picked = Some(i);
        }
    }
    ui.add_space(6.0);
    match picked {
        Some(i) => {
            *selected = i;
            true
        }
        None => false,
    }
}

/// A section: a short gold bar, `title` in the app's heading ink and a chevron at the right end; a
/// click folds or opens the rows `add` draws below it. A hairline keeps it apart from the section
/// above it. Open at first when `default_open`; the choice is kept under `id`.
pub fn section(ui: &mut Ui, id: egui::Id, title: &str, default_open: bool, add: impl FnOnce(&mut Ui)) {
    let mut open = ui.data_mut(|d| *d.get_persisted_mut_or(id, default_open));
    let c = Colors::of(ui);
    let width = ui.available_width().max(1.0);
    let old_gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
    if follows_a_section(ui) {
        ui.add_space(6.0);
        let (line, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
        ui.painter().rect_filled(line, 0.0, c.hairline);
    }
    ui.add_space(8.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, HEADING_H), Sense::click());
    let bar = Rect::from_min_size(pos2(rect.left(), rect.center().y - 8.0), vec2(3.0, 16.0));
    ui.painter().rect_filled(bar, 1.0, c.bar);
    let chevron = Rect::from_center_size(pos2(rect.right() - 8.0, rect.center().y), vec2(14.0, 14.0));
    let hint = if resp.hovered() || resp.has_focus() { c.text } else { c.muted };
    crate::paint_named(ui.painter(), chevron, if open { "chevron-down" } else { "chevron-right" }, hint, false, false);
    let font = FontId::proportional(13.0);
    let size = ui.painter().layout_no_wrap(title.to_string(), font.clone(), c.heading).size();
    let w = size.x.min(rect.width() - 34.0).max(0.0);
    let at = Rect::from_min_size(pos2(rect.left() + 10.0, rect.center().y - size.y / 2.0), vec2(w, size.y));
    let label = ui.put(at, egui::Label::new(egui::RichText::new(title).font(font).color(c.heading).strong()).selectable(false).truncate());
    let resp = resp.labelled_by(label.id);
    if resp.clicked() || label.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
    }
    if open {
        ui.add_space(6.0);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            add(ui);
        });
    }
    ui.add_space(4.0);
    ui.spacing_mut().item_spacing.y = old_gap;
    let end = SectionEnd { pass: ui.ctx().cumulative_pass_nr(), layer: ui.layer_id(), left: rect.left() };
    ui.data_mut(|d| d.insert_temp(section_end_id(), end));
}

/// [`section`], under the name panes used while headings had a second look.
pub fn section_ruled(ui: &mut Ui, id: egui::Id, title: &str, default_open: bool, add: impl FnOnce(&mut Ui)) {
    section(ui, id, title, default_open, add);
}

/// Where and when the last section was drawn, so the next one knows it follows it.
#[derive(Clone, Copy)]
struct SectionEnd {
    pass: u64,
    layer: egui::LayerId,
    left: f32,
}

fn section_end_id() -> egui::Id {
    id("krub_pane_section_end")
}

/// Whether a section was already drawn above this place in this pass.
fn follows_a_section(ui: &Ui) -> bool {
    let (pass, layer, left) = (ui.ctx().cumulative_pass_nr(), ui.layer_id(), ui.cursor().left());
    ui.data(|d| d.get_temp::<SectionEnd>(section_end_id())).is_some_and(|e| e.pass == pass && e.layer == layer && (e.left - left).abs() < 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(f: impl FnMut(&mut Ui)) -> egui::Context {
        let ctx = egui::Context::default();
        let mut f = f;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| f(ui));
        out.textures_delta.clear();
        ctx
    }

    #[test]
    fn segments_share_the_width_and_remember_the_choice() {
        let tabs = id("tabs");
        let segs = || {
            [
                Segment { icon: "paint", label: "Fill and Line".into() },
                Segment { icon: "sparkles", label: "Effects".into() },
                Segment { icon: "dimensions", label: "A much longer label than the others".into() },
            ]
        };
        let mut got = usize::MAX;
        let ctx = run(|ui| got = segmented(ui, tabs, &segs(), 0));
        assert_eq!(got, 0);
        ctx.data_mut(|d| d.insert_persisted(tabs, 2usize));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| got = segmented(ui, tabs, &segs(), 0));
        out.textures_delta.clear();
        assert_eq!(got, 2, "the stored choice");
        ctx.data_mut(|d| d.insert_persisted(tabs, 9usize));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| got = segmented(ui, tabs, &segs(), 0));
        out.textures_delta.clear();
        assert_eq!(got, 2, "an out-of-range choice is clamped");
        let mut none = usize::MAX;
        let _ = run(|ui| none = segmented(ui, id("empty"), &[], 0));
        assert_eq!(none, 0);
    }

    #[test]
    fn a_folded_section_draws_nothing_below_its_heading() {
        let sec = id("sec");
        let mut drawn = false;
        let ctx = run(|ui| section(ui, sec, "Line", true, |_| drawn = true));
        assert!(drawn, "open at first");
        ctx.data_mut(|d| d.insert_persisted(sec, false));
        drawn = false;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| section(ui, sec, "Line", true, |_| drawn = true));
        out.textures_delta.clear();
        assert!(!drawn, "folded");
    }
}
