//! What floats over the cells: the ribbon with the formula bar, and the side panel. The glass and
//! the sliding are [`krub_glass`], shared by the three apps.

use egui::{Area, Id, Layout, Margin, Order, Rect, Ui, UiBuilder, pos2};
use krub_glass::{Place, Spec};

use crate::SheetApp;
use crate::theme::Tokens;

/// The side panel.
pub(crate) const PANEL: &str = "task_pane";

/// The layer of the ribbon and the formula bar.
pub(crate) fn top_id() -> Id {
    Id::unique("khit_floating_top")
}

/// Whether the cells run up under the ribbon and the formula bar: in the see-through ribbon style.
pub(crate) fn top_floats(app: &SheetApp) -> bool {
    app.ui.ribbon_style.full_glass()
}

/// Draw the ribbon, the notice bar and the formula bar (`add`) at the top of `ui`: on a layer over
/// the cells when they are see-through. Either way the sheet's own part of the window starts below.
pub(crate) fn top(app: &mut SheetApp, ui: &mut Ui, add: impl FnOnce(&mut SheetApp, &mut Ui)) {
    app.grid.under_top = None;
    if !top_floats(app) {
        add(app, ui);
        return;
    }
    let ctx = ui.ctx().clone();
    let room = ui.available_rect_before_wrap();
    let used = Area::new(top_id())
        .order(Order::Middle)
        .fixed_pos(room.min)
        .default_size(room.size())
        .movable(false)
        .constrain(false)
        .fade_in(false)
        .show(&ctx, |layer| {
            let mut bars = layer.new_child(UiBuilder::new().max_rect(room).layout(Layout::top_down(egui::Align::Min)));
            bars.set_clip_rect(ctx.content_rect());
            add(app, &mut bars);
            let end = bars.available_rect_before_wrap().top().clamp(room.top(), room.bottom());
            let used = Rect::from_min_max(room.min, pos2(room.right(), end));
            layer.expand_to_include_rect(used);
            used
        })
        .inner;
    egui::Panel::top("under_floating_top").exact_size(used.height()).frame(egui::Frame::NONE).show_separator_line(false).show(ui, |_| {});
    app.grid.under_top = Some(ctx.content_rect().top());
}

/// A press on the ribbon or the side panel brings its layer to the front, over an open window: put
/// the windows back above it, File's too, and an open dialog above File's.
pub(crate) fn keep_windows_above(ctx: &egui::Context, dialog: bool) {
    use krub_glass::pane_id;
    use krub_icons::file_windows::{PAGE, SETTINGS};
    let [top, panel, settings, page] = [top_id(), pane_id(PANEL), pane_id(SETTINGS), pane_id(PAGE)];
    krub_glass::keep_windows_above(ctx, &[top, panel]);
    if dialog {
        krub_glass::keep_windows_above(ctx, &[top, panel, settings, page]);
    }
}

/// One of the bars at the top as see-through glass, with a hairline along its lower edge.
pub(crate) fn bar_glass(app: &SheetApp, ui: &Ui, rect: Rect) {
    let t = Tokens::get(ui.ctx());
    app.glass.surface(ui.painter(), rect, 0.0, t.dark, app.ui.glass_opacity);
    krub_icons::chrome::bottom_edge(ui.painter(), rect, t.dark);
}

impl SheetApp {
    /// Whether anything slides or glides: View › Animations is on and the system doesn't ask for
    /// less motion.
    pub fn animations_on(&self) -> bool {
        self.ui.animations && krub_glass::Animations::System.enabled(self.system_animations)
    }

    /// Ask the host for the system's animation setting.
    pub(crate) fn read_system_animations(&mut self) {
        self.system_animations = self.services.animations_enabled.as_ref().and_then(|ask| ask());
    }
}

/// Whether the panels and File's windows slide and grow in this frame.
pub(crate) fn moves(app: &SheetApp, ctx: &egui::Context) -> bool {
    app.animations_on() && ctx.global_style().animation_time > 0.0 && !app.shots.in_flight()
}

/// Find the side panel's place in this frame, sliding when it is shown or hidden (View ›
/// Animations, and the system's own setting). `None` when nothing of it shows.
pub(crate) fn place(app: &mut SheetApp, ui: &Ui, width: f32, shown: bool) -> Option<Place> {
    let animate = moves(app, ui.ctx());
    app.sides.place(ui.ctx(), ui.available_rect_before_wrap(), Spec { name: PANEL, right: true, width, shown, animate })
}

/// The side panel at `place`: a rounded sheet of glass over the cells.
pub(crate) fn side_pane(app: &mut SheetApp, ui: &Ui, place: Place, margin: Margin, add: impl FnOnce(&mut SheetApp, &mut Ui)) {
    let (glass, opacity) = (app.glass.clone(), app.ui.glass_opacity);
    glass.float(ui.ctx(), place, opacity, margin, |ui| krub_icons::kit::draw_on_glass(ui, |ui| add(app, ui)));
}
