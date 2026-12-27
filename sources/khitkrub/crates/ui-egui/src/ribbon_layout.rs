//! Ribbon dimensions and column placement ported from KhianKrub's b2f99125 change.
//! Keep the same logical grid in KhitKrub and PhutKrub.

use egui::{Ui, vec2};

/// The one-line ribbon (owner, 2026-12-06, as in KhianKrub): one row of small buttons. Groups
/// that had two rows draw them side by side ([`column`]), large buttons draw small.
pub const CONTENT_H: f32 = krub_icons::chrome::LINE_H;
/// Space above and below the ribbon's line (single-bar style).
pub const RIBBON_PAD: f32 = 5.0;
/// The ribbon under the tab strip in single-bar style: one line and its padding.
pub const RIBBON_H: f32 = CONTENT_H + 2.0 * RIBBON_PAD;
/// Space above and below the ribbon's line in grouped-capsule styles, as in the other apps.
pub const BUBBLE_RIBBON_PAD: f32 = krub_icons::chrome::CAPSULE_LINE_PAD;
pub const BUBBLE_RIBBON_PAD_BELOW: f32 = krub_icons::chrome::CAPSULE_LINE_PAD_BELOW;
/// The ribbon under the tab strip in grouped-capsule styles.
pub const BUBBLE_RIBBON_H: f32 = krub_icons::chrome::CAPSULE_RIBBON_H;
/// A large button outside the ribbon line (two rows of small buttons, or one large button as tall
/// as both: the former two-size ribbon of 2026-11-13).
pub const BIG_H: f32 = krub_icons::chrome::CONTENT_H;
pub const CONTENT_MARGIN: f32 = 8.0;
pub const BIG_MIN_W: f32 = 44.0;
/// Small buttons: icon only in the ribbon (the name is the tooltip), 32 × 32 with 22 px icon (matching KhianKrub).
pub const SMALL_W: f32 = 32.0;
pub const SMALL_H: f32 = 32.0;
pub const SMALL_ICON: f32 = 22.0;
/// Large buttons: a 24 px icon over a label of up to two lines.
pub const BIG_ICON: f32 = 24.0;
pub const BIG_ICON_Y: f32 = 17.0;
pub const BIG_LABEL_Y: f32 = 31.0;
pub const LABEL_PITCH: f32 = 13.0;
pub const LABEL_LINE_H: f32 = 14.0;
pub const ROW_GAP: f32 = 4.0;

const _: () = assert!(SMALL_H <= CONTENT_H);
const _: () = assert!(BIG_LABEL_Y + LABEL_PITCH + LABEL_LINE_H <= BIG_H);
const _: () = assert!(BIG_ICON_Y + BIG_ICON / 2.0 <= BIG_LABEL_Y);

#[cfg(test)]
thread_local! {
    /// Ribbon columns (and whole tabs) drawn taller than the two rows ([`CONTENT_H`]).
    pub(crate) static TALL_GROUPS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

struct CapsuleState {
    slot: egui::layers::ShapeIdx,
    start_x: f32,
    after_pad_x: f32,
    row_top: f32,
    dark: bool,
}

thread_local! {
    /// Active translucent pill capsule state while drawing a grouped-capsule ribbon row.
    static CAPSULE: std::cell::RefCell<Option<CapsuleState>> = const { std::cell::RefCell::new(None) };
}

/// Start tracking frosted pill capsules for the current horizontal ribbon row.
pub(crate) fn begin_capsules(ui: &mut Ui, dark: bool) {
    let slot = ui.painter().add(egui::Shape::Noop);
    let start_x = ui.cursor().min.x;
    let row_top = ui.cursor().min.y;
    ui.add_space(6.0);
    let after_pad_x = ui.cursor().min.x;
    CAPSULE.with(|c| {
        *c.borrow_mut() = Some(CapsuleState { slot, start_x, after_pad_x, row_top, dark });
    });
}

fn finish_capsule(ui: &mut Ui, st: CapsuleState) -> bool {
    if ui.cursor().min.x <= st.after_pad_x + 1.0 {
        return false;
    }
    let gap = ui.spacing().item_spacing.x;
    let end_x = ui.cursor().min.x - gap + 6.0;
    ui.add_space((6.0 - gap).max(0.0));
    let line = egui::Rect::from_min_max(egui::pos2(st.start_x, st.row_top), egui::pos2(end_x, st.row_top + CONTENT_H));
    ui.painter().set(st.slot, krub_icons::chrome::capsule(krub_icons::chrome::capsule_rect(line), st.dark));
    true
}

/// Close the current pill capsule and open a new one when `sep(ui)` is called inside a
/// grouped-capsule ribbon. Returns `true` if handled (so the caller skips the flat vertical rule).
pub(crate) fn split_capsule(ui: &mut Ui) -> bool {
    let Some(st) = CAPSULE.with(|c| c.borrow_mut().take()) else {
        return false;
    };
    let dark = st.dark;
    if finish_capsule(ui, st) {
        ui.add_space(6.0);
    }
    begin_capsules(ui, dark);
    true
}

/// Close the trailing pill capsule at the end of a grouped-capsule ribbon row.
pub(crate) fn end_capsules(ui: &mut Ui) {
    if let Some(st) = CAPSULE.with(|c| c.borrow_mut().take()) {
        finish_capsule(ui, st);
    }
}

/// Center a column inside the ribbon body, using its measured height from the
/// preceding pass. Nested rows keep their ordinary layout. A changed measurement
/// discards the pass so a stale offset is never presented as the final frame.
pub fn column<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    if on_line(ui) {
        // The one-line ribbon: the column's rows stand side by side.
        return ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                add(ui)
            })
            .inner;
    }
    let id = ui.next_auto_id().with("ribbon_column_height");
    // Centred in the ribbon's row only; in a side pane the columns just wrap.
    let center = !crate::widgets::pane_mode() && ui.layout().is_horizontal() && ui.available_height() >= BIG_H - 0.5;
    let last: Option<f32> = ui.data(|data| data.get_temp(id));
    let pad = if center { last.map_or(0.0, |height| ((BIG_H - height) / 2.0).max(0.0).floor()) } else { 0.0 };
    let inner = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(1.0, 0.0);
        ui.add_space(pad);
        add(ui)
    });
    let height = inner.response.rect.height() - pad;
    #[cfg(test)]
    if center && height > BIG_H + 0.5 {
        TALL_GROUPS.with(|g| g.borrow_mut().push(format!("column at x {:.0}: {height:.1}", inner.response.rect.min.x)));
    }
    if center && last.is_none_or(|previous| (previous - height).abs() > 0.5) {
        ui.data_mut(|data| data.insert_temp(id, height));
        ui.ctx().request_discard("ribbon column height");
    }
    inner.inner
}

/// Number badges take up the same horizontal space in each editor.
pub const TAB_BADGE_SPACE: f32 = 21.0;
const TAB_GAP: f32 = 4.0;
const OVERFLOW_WIDTH: f32 = 24.0;

/// Centre the visible tabs in the window (or start them at `left`), clamped between File and the action buttons.
/// A selected tab takes priority over contextual tabs and then the ordinary tabs.
pub fn tab_slots(strip: egui::Rect, left: f32, right: f32, tabs: &[(f32, u8)], centered: bool) -> (Vec<Option<egui::Rect>>, Option<egui::Rect>) {
    let available = (right - left).max(0.0);
    let mut visible = vec![true; tabs.len()];
    let mut width: f32 = tabs.iter().map(|(w, _)| w + TAB_GAP).sum();
    let overflow = width > available;
    let menu_width = if overflow { OVERFLOW_WIDTH.min(available) } else { 0.0 };
    if overflow {
        for priority in 0..=2 {
            for (fit, (w, p)) in visible.iter_mut().zip(tabs).rev() {
                if width + menu_width <= available {
                    break;
                }
                if *p == priority {
                    *fit = false;
                    width -= w + TAB_GAP;
                }
            }
        }
    }
    // Each tab counts the gap after it: the last one's only when the » menu follows.
    let occupied = if menu_width > 0.0 { width.max(0.0) + menu_width } else { (width - TAB_GAP).max(0.0) };
    // Centred by default; off (Options › General) the tabs start at the left, right after File.
    let mut x = if centered { (strip.center().x - occupied / 2.0).clamp(left, (right - occupied).max(left)) } else { left };
    let slots = tabs
        .iter()
        .zip(visible)
        .map(|((width, _), fit)| {
            fit.then(|| {
                let rect = egui::Rect::from_min_size(egui::pos2(x, strip.top()), vec2(*width, strip.height()));
                x += width + TAB_GAP;
                rect
            })
        })
        .collect();
    let menu = (menu_width > 0.0).then(|| egui::Rect::from_min_size(egui::pos2(x, strip.top()), vec2(menu_width, strip.height())));
    (slots, menu)
}

/// `lit` fills the number badge with that colour (gold while choosing a tab by number,
/// `krub_icons::tab_keys`) instead of white.
pub fn tab_label(
    p: &egui::Painter,
    rect: egui::Rect,
    label: &str,
    font: egui::FontId,
    color: egui::Color32,
    badge: Option<(usize, egui::Color32)>,
    lit: Option<egui::Color32>,
) {
    let mut center = rect.center();
    if let Some((number, ink)) = badge {
        let pos = egui::pos2(rect.left() + 16.0, center.y);
        p.circle_filled(pos, 8.0, lit.unwrap_or(egui::Color32::WHITE));
        p.circle_stroke(pos, 8.0, egui::Stroke::new(0.6, ink.gamma_multiply(0.38)));
        p.text(pos, egui::Align2::CENTER_CENTER, number, egui::FontId::proportional(9.0), ink);
        center.x += TAB_BADGE_SPACE / 2.0;
    }
    p.text(center, egui::Align2::CENTER_CENTER, label, font, color);
}

/// Small controls are packed into rows while each button keeps its own width.
pub fn column_top<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    if on_line(ui) {
        return ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                add(ui)
            })
            .inner;
    }
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing = vec2(1.0, 0.0);
        add(ui)
    })
    .inner
}

pub const RIBBON_COMMANDS: &str = "krub_ribbon_commands";

pub fn in_ribbon(ui: &Ui) -> bool {
    ui.stack().iter().any(|node| node.tags().contains(RIBBON_COMMANDS))
}

/// Whether `ui` draws on the ribbon's one line (not in a side pane, where the same controls wrap).
pub fn on_line(ui: &Ui) -> bool {
    !crate::widgets::pane_mode() && in_ribbon(ui)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Align, CentralPanel, Context, Layout, RawInput, Rect, Sense};

    #[test]
    fn tab_row_centers_and_keeps_the_selected_tab_in_a_narrow_window() {
        let strip = Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 30.0));
        let items = [(70.0, 0), (90.0, 2), (110.0, 0), (80.0, 1)];
        let (slots, more) = tab_slots(strip, 50.0, 730.0, &items, true);
        assert!(more.is_none());
        let center = slots.into_iter().flatten().fold(Rect::NOTHING, Rect::union).center().x;
        assert!((center - strip.center().x).abs() <= 1.1);
        let (slots, more) = tab_slots(strip, 50.0, 260.0, &items, true);
        assert!(slots.get(1).is_some_and(Option::is_some));
        assert!(slots.get(3).is_some_and(Option::is_some));
        assert!(more.is_some_and(|rect| rect.right() <= 260.0));
        assert!(slots.into_iter().flatten().all(|rect| rect.left() >= 50.0 && rect.right() <= 260.0));
    }

    fn measure(ctx: &Context, count: usize, room: f32) -> (Rect, Vec<Rect>) {
        let mut large = Rect::NOTHING;
        let mut rows = Vec::new();
        let mut output = ctx.run_ui(RawInput::default(), |root| {
            rows.clear();
            CentralPanel::default().show(root, |ui| {
                ui.allocate_ui_with_layout(vec2(240.0, room), Layout::left_to_right(Align::Min), |ui| {
                    large = ui.allocate_exact_size(vec2(44.0, room), Sense::click()).0;
                    column(ui, |ui| {
                        for row in 0..count {
                            if count == 2 && row == 1 {
                                ui.add_space(ROW_GAP);
                            }
                            rows.push(ui.allocate_exact_size(vec2(SMALL_W, SMALL_H), Sense::click()).0);
                        }
                    });
                });
            });
        });
        output.textures_delta.clear();
        (large, rows)
    }

    #[test]
    fn two_rows_center_without_clipping() {
        // The two-size ribbon has two rows at most (owner, 2026-11-13).
        for count in [2] {
            let ctx = Context::default();
            let _ = measure(&ctx, count, BIG_H);
            let (large, rows) = measure(&ctx, count, BIG_H);
            let bounds = rows.iter().copied().fold(Rect::NOTHING, Rect::union);
            assert!((bounds.center().y - large.center().y).abs() <= 0.5);
            assert!(bounds.top() >= large.top() && bounds.bottom() <= large.bottom());
            for pair in rows.windows(2) {
                let gap = pair.get(1).map(|r| r.top()).unwrap_or_default() - pair.first().map(|r| r.bottom()).unwrap_or_default();
                assert!((gap - if count == 2 { ROW_GAP } else { 0.0 }).abs() <= 0.5);
            }
        }
    }

    #[test]
    fn a_changed_column_height_is_recentered() {
        let ctx = Context::default();
        let _ = measure(&ctx, 3, BIG_H);
        let _ = measure(&ctx, 2, BIG_H);
        let (large, rows) = measure(&ctx, 2, BIG_H);
        let bounds = rows.iter().copied().fold(Rect::NOTHING, Rect::union);
        assert!((bounds.center().y - large.center().y).abs() <= 0.5);
    }

    #[test]
    fn a_nested_short_row_does_not_get_ribbon_padding() {
        let ctx = Context::default();
        let _ = measure(&ctx, 1, SMALL_H);
        let (large, rows) = measure(&ctx, 1, SMALL_H);
        let row = rows.first().copied().unwrap_or(Rect::NOTHING);
        assert!((row.top() - large.top()).abs() <= 0.5);
    }
}
