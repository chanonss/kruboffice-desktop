//! The side panels floating over the slide, and the room the slide keeps clear for them. The
//! glass and the sliding are [`krub_glass`], shared by the three apps.

use egui::{CursorIcon, Margin, Rect, Sense, Ui, pos2};
use krub_glass::{GAP, Place, RADIUS, Spec};

use crate::state::ViewMode;
use crate::{SlideApp, ribbon};

/// The panel on the left: the slide thumbnails, the masters or the outline.
pub const LEFT: &str = "left_pane";
/// The panel on the right: the task and object panes.
pub const RIGHT: &str = "right_pane";
/// The speaker notes, between them.
pub const NOTES: &str = "notes_pane";

/// How high the notes can be dragged.
const NOTES_HEIGHT: std::ops::RangeInclusive<f32> = 36.0..=400.0;

/// How wide the thumbnails and the outline can be dragged, and how wide they are at first.
pub(crate) const THUMBS: (std::ops::RangeInclusive<f32>, f32) = (150.0..=420.0, 236.0);
pub(crate) const OUTLINE: (std::ops::RangeInclusive<f32>, f32) = (220.0..=600.0, 360.0);

/// How small the slide may get between the two panels before the left one gives way.
const LEAST_SCALE: f32 = 0.6;

/// `width` within `(range, usual)`; a settings file may hold anything.
pub(crate) fn width_in(width: f32, (range, usual): &(std::ops::RangeInclusive<f32>, f32)) -> f32 {
    if width.is_finite() { width.clamp(*range.start(), *range.end()) } else { *usual }
}

impl SlideApp {
    /// Whether the panel on the left is to show.
    pub fn left_shown(&self) -> bool {
        !self.left_gave_way && if self.ui.view == ViewMode::Outline { !self.outline_hidden } else { self.ui.show_thumbs }
    }

    /// Show or hide the panel on the left, as the button at the bar's left end does.
    pub fn toggle_left(&mut self) {
        let show = !self.left_shown();
        self.left_gave_way = false;
        if self.ui.view == ViewMode::Outline { self.outline_hidden = !show } else { self.ui.show_thumbs = show }
    }

    /// Whether panels slide and menus fade: the Animation effects setting. A host that watches no
    /// system setting (tests, pictures) has them only when they are turned on.
    pub fn animations_on(&self) -> bool {
        self.ui.animations == krub_glass::Animations::On
            || (self.services.animations_enabled.is_some() && self.ui.animations.enabled(self.system_animations))
    }

    /// Ask the host for the system's animation setting.
    pub(crate) fn read_system_animations(&mut self) {
        self.system_animations = self.services.animations_enabled.as_ref().and_then(|ask| ask());
    }
}

/// Where the window can't show both panels beside a slide of a useful size, the left one gives way
/// by itself (owner, 2026-12-23). That is never saved as the person's choice.
pub(crate) fn make_room(app: &mut SlideApp, ctx: &egui::Context, right_shown: bool) {
    let slide = app.session.active().map_or(960.0, |d| d.doc.slide_size.width as f32);
    let slide = if slide.is_finite() { slide.clamp(1.0, 960.0) } else { 960.0 };
    let left = if app.ui.view == ViewMode::Outline { OUTLINE.1 } else { THUMBS.1 };
    let need = slide * LEAST_SCALE + 2.0 * crate::canvas::MARGIN + left + crate::panels::PANE_W + 2.0 * GAP;
    let shown = app.left_shown();
    let stays = app.make_room.step(ctx.content_rect().width(), need, shown, right_shown);
    if stays != shown {
        app.left_gave_way = !stays;
    }
}

/// Find the place of the panel `name` in this frame, sliding when it is shown or hidden. `None`
/// when nothing of it shows.
pub(crate) fn place(app: &mut SlideApp, ui: &Ui, name: &'static str, width: f32, shown: bool) -> Option<Place> {
    // The canvas's part of the window, from the ribbon's lower edge down.
    let mut room = ui.available_rect_before_wrap();
    room.min.y = (room.min.y + ribbon::floating_top_inset(app)).min(room.max.y);
    let spec = Spec { name, right: name == RIGHT, width, shown, animate: app.animations_on() };
    app.sides.place(ui.ctx(), room, spec)
}

/// A side panel at `place`: a rounded sheet of glass over the slide.
pub(crate) fn side_pane(app: &mut SlideApp, ui: &Ui, place: Place, margin: Margin, add: impl FnOnce(&mut SlideApp, &mut Ui)) {
    let (glass, opacity) = (app.glass.clone(), app.ui.glass_opacity);
    glass.float(ui.ctx(), place, opacity, margin, |ui| krub_icons::kit::draw_on_glass(ui, |ui| add(app, ui)));
}

/// The left panel's right edge, which drags to another width within `range`.
pub(crate) fn resize_edge(ui: &mut Ui, rect: Rect, width: &mut f32, range: &std::ops::RangeInclusive<f32>) {
    let strip = Rect::from_min_max(pos2(rect.max.x - 6.0, rect.min.y + RADIUS), pos2(rect.max.x, (rect.max.y - RADIUS).max(rect.min.y + RADIUS)));
    if let Some(at) = dragged_edge(ui, strip, rect.max.x, 0) {
        *width = (at - rect.min.x).round().clamp(*range.start(), *range.end());
    }
}

/// Where the pointer drags the edge lying at `edge` (across: `axis` 0, up and down: 1) by `strip`.
fn dragged_edge(ui: &mut Ui, strip: Rect, edge: f32, axis: usize) -> Option<f32> {
    let grip = ui.interact(strip, ui.scope_id().with("resize_edge"), Sense::drag());
    let grab_id = grip.id.with("grab");
    if grip.hovered() || grip.dragged() {
        ui.ctx().set_cursor_icon(if axis == 0 { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical });
    }
    if grip.is_pointer_button_down_on()
        && let Some(from) = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.press_origin()).flatten())
    {
        ui.data_mut(|d| d.insert_temp(grab_id, edge - from[axis]));
    }
    let grab = ui.data(|d| d.get_temp::<f32>(grab_id))?;
    grip.dragged().then(|| grip.interact_pointer_pos()).flatten().map(|at| at[axis] + grab)
}

/// The speaker notes under the slide: a sheet of the panels' glass between them, one gap from each
/// and from the status bar. It is as wide as they leave room for, also while they slide, and its
/// upper edge drags. The slide is fitted above it ([`SlideApp::notes_room`]).
pub(crate) fn notes_card(app: &mut SlideApp, ui: &Ui, add: impl FnOnce(&mut SlideApp, &mut Ui)) {
    let mut room = ui.available_rect_before_wrap();
    room.min.y = (room.min.y + ribbon::floating_top_inset(app)).min(room.max.y);
    let (clear, _) = app.sides.clear(room);
    // At least a strip of the slide stays above the notes.
    let most = (room.height() - GAP - 120.0).clamp(*NOTES_HEIGHT.start(), *NOTES_HEIGHT.end());
    let height = app.ui.notes_height.clamp(*NOTES_HEIGHT.start(), most);
    let bottom = room.max.y - GAP;
    let rect = Rect::from_min_max(pos2(clear.min.x + GAP, bottom - height), pos2(clear.max.x - GAP, bottom));
    if rect.width() < 2.0 * RADIUS || rect.min.y < room.min.y {
        return;
    }
    app.notes_room = height + GAP;
    let (glass, opacity) = (app.glass.clone(), app.ui.glass_opacity);
    egui::Area::new(krub_glass::pane_id(NOTES))
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .default_size(rect.size())
        .movable(false)
        .constrain(false)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            ui.set_clip_rect(room);
            ui.expand_to_include_rect(rect);
            glass.panel(ui, rect, ui.visuals().dark_mode, opacity, room.min.y);
            let strip = Rect::from_min_max(pos2(rect.min.x + RADIUS, rect.min.y), pos2(rect.max.x - RADIUS, rect.min.y + 6.0));
            if let Some(at) = dragged_edge(ui, strip, rect.min.y, 1) {
                app.ui.notes_height = (bottom - at).round().clamp(*NOTES_HEIGHT.start(), most);
            }
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect - Margin::symmetric(12, 7)));
            inside.set_clip_rect(rect.shrink(1.0));
            krub_icons::kit::draw_on_glass(&mut inside, |ui| add(app, ui));
        });
    ui.ctx().data_mut(|d| d.insert_temp(notes_rect_id(), rect));
}

fn notes_rect_id() -> egui::Id {
    egui::Id::unique("notes_card_rect")
}

/// Where the notes lie on the screen now; `None` while they don't show.
pub(crate) fn notes_rect(app: &SlideApp, ctx: &egui::Context) -> Option<Rect> {
    if app.notes_room > 0.0 { ctx.data(|d| d.get_temp(notes_rect_id())) } else { None }
}

/// A press on the ribbon or a side panel brings its layer to the front, over an open window: put
/// the windows back above it, File's too, and an open dialog above File's.
pub(crate) fn keep_windows_above(ctx: &egui::Context, dialog: bool) {
    use krub_glass::pane_id;
    use krub_icons::file_windows::{PAGE, SETTINGS};
    let [left, right, notes, ribbon] = [pane_id(LEFT), pane_id(RIGHT), pane_id(NOTES), ribbon::floating_id()];
    krub_glass::keep_windows_above(ctx, &[left, right, notes, ribbon]);
    if dialog {
        krub_glass::keep_windows_above(ctx, &[left, right, notes, ribbon, pane_id(SETTINGS), pane_id(PAGE)]);
    }
}

/// Whether `pos` is on the slide's canvas: below the ribbon, not on a panel or a window of File. The gaps around the
/// panels and the notes are the canvas's.
pub(crate) fn on_canvas(app: &SlideApp, ctx: &egui::Context, pos: egui::Pos2) -> bool {
    app.canvas_view.is_some_and(|r| r.contains(pos))
        && !krub_glass::is_panel_point(ctx, &[LEFT, RIGHT], pos)
        && !krub_icons::file_windows::is_at(ctx, pos)
        && !notes_rect(app, ctx).is_some_and(|r| r.contains(pos))
}
