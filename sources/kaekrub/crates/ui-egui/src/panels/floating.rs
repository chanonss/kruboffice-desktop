//! KaeKrub: the side panels as KrubOffice draws them: rounded sheets of glass over the document, with a gap around them.
//! Which panels are open, on which side and how wide stays in the dock's workspace ([`side_panels`]); this draws them.

use craft::behavior::dock::Action;
use craft::behavior::{DockSide, IconId};
use craft::keymap::CommandRef;
use craft::ui::buttons::IconButton;
use craft::ui::contract::overlay::on_own_layer;
use craft::ui::contract::{Props as _, Show as _, ShowContainer as _};
use craft::ui::display::Icon;
use craft::ui::layout_components::Stack;
use craft::ui::primitives::IconSpec;
use egui::accesskit::Role;
use egui::{Align, CornerRadius, FontId, Id, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use krub_glass::{Place, Sides, Spec};
use krub_icons::kit;

use super::side_panels::{self, PanelId};
use crate::chrome::glass;
use crate::{LeftPanel, PdfCraftApp};

/// The room between a panel's edge and what is in it.
const MARGIN: Margin = Margin { left: 12, right: 12, top: 10, bottom: 10 };
/// The heading row's height.
const HEADING_H: f32 = 32.0;
/// How far an arrow key moves a panel's edge.
const KEY_STEP: f32 = 16.0;

/// The panels beside the document in this pass.
pub(super) struct Beside {
    /// The room they take.
    pub sides: Sides,
    navigation: Option<Place>,
    tools: Option<Place>,
}

/// Places the open panels in `room`, the document's area above the status bar.
pub(super) fn place(app: &PdfCraftApp, ui: &Ui, room: Rect, navigation: bool, tools: bool) -> Beside {
    // Frames so far apart that a slide would show in one of them at most show the panel in place.
    let animate = !app.animation_effects.reduced(None) && f64::from(ui.input(|i| i.predicted_dt)) * 2.0 < krub_glass::SLIDE_SECS;
    // The panels' sides are the reading direction's: a right-to-left interface mirrors them.
    let rtl = craft::ui::runtime::env::Env::of(ui).direction == craft_i18n::Direction::Rtl;
    let navigation_right = (app.rail_side != DockSide::Start) != rtl;
    let width = app.panel_width.width();
    let mut sides = Sides::default();
    let spec = |name, right, shown| Spec { name, right, width, shown, animate };
    let navigation = sides.place(ui.ctx(), room, spec(glass::NAVIGATION, navigation_right, navigation));
    let tools = sides.place(ui.ctx(), room, spec(glass::TOOLS, !navigation_right, tools));
    Beside { sides, navigation, tools }
}

/// Draws the navigation panel, before the document in the reading order.
pub(super) fn navigation(app: &mut PdfCraftApp, ui: &Ui, beside: &Beside) {
    let Some(place) = beside.navigation else { return };
    // While it slides away the panel still shows what it held.
    let panel = side_panels::open_side(&app.dock).and_then(PanelId::side).unwrap_or(app.last_right);
    let title = side_panels::side_title(panel);
    float(app, ui, place, panel.into(), &title, |app, ui| {
        if side_panels::carries_navigation_tiles(panel) {
            side_panels::navigation_header(app, ui, panel);
        }
        // The panels' lists take the row they are on from a container's memory.
        Stack::new().fill().show(ui, |ui, cx| ui.push_id("body", |ui| super::right::panel_body(app, ui, cx, panel)).inner);
    });
}

/// Draws the tools panel, after the document.
pub(super) fn tools(app: &mut PdfCraftApp, ui: &Ui, beside: &Beside) {
    let Some(place) = beside.tools else { return };
    let title = side_panels::tools_title(app).to_owned();
    float(app, ui, place, PanelId::Tools, &title, super::left_panel);
}

/// The room a panel's title leaves for its menu's button.
const MENU_W: f32 = 34.0;

/// A panel's sheet at `place`: its heading, `body` in the rest, and the edge that resizes it.
fn float(app: &mut PdfCraftApp, ui: &Ui, place: Place, panel: PanelId, title: &str, body: impl FnOnce(&mut PdfCraftApp, &mut Ui)) {
    // A measuring run draws nothing on a layer: it would stand there beside the real one.
    if ui.is_sizing_pass() {
        return;
    }
    let (sheet, opacity) = (app.glass.clone(), app.glass_opacity);
    let room = place.rect;
    let page_side = ui.max_rect().center().x;
    sheet.float(ui.ctx(), place, opacity, MARGIN, |ui| {
        let ctx = ui.ctx().clone();
        let draw = || {
            kit::draw_on_glass(ui, |ui| {
                ui.push_id(panel, |ui| {
                    let region = ui.interact(ui.max_rect(), ui.scope_id().with("panel"), Sense::hover());
                    ui.ctx().accesskit_node_builder(region.id, |node| {
                        node.set_role(Role::TabPanel);
                        node.set_label(title);
                        let at = room;
                        // `interact` gives a node no bounds of its own.
                        node.set_bounds(egui::accesskit::Rect {
                            x0: at.left().into(),
                            y0: at.top().into(),
                            x1: at.right().into(),
                            y1: at.bottom().into(),
                        });
                    });
                    // What it holds is inside it for a screen reader too.
                    let mut ui = ui.new_child(UiBuilder::new().max_rect(ui.max_rect()).id_salt("inside").accessibility_parent(region.id));
                    let ui = &mut ui;
                    ui.spacing_mut().item_spacing.y = 6.0;
                    heading(app, ui, panel, title);
                    let footer = panel == PanelId::Tools && app.left != LeftPanel::CalculationOrder && super::tools::has_footer(app);
                    let mut rest = ui.available_rect_before_wrap();
                    if footer {
                        // The footer stands at the panel's end; its height is the one it had in the last pass.
                        let key = ui.scope_id().with("footer");
                        let height = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(76.0);
                        let at = Rect::from_min_max(pos2(rest.left(), (rest.bottom() - height).max(rest.top())), rest.max);
                        let mut foot = ui.new_child(UiBuilder::new().max_rect(at).id_salt("footer"));
                        super::tools::footer(app, &mut foot);
                        let used = foot.min_rect().height();
                        if (used - height).abs() > 0.5 {
                            ui.data_mut(|d| d.insert_temp(key, used));
                            ui.ctx().request_repaint();
                        }
                        rest.max.y = at.top() - 6.0;
                    }
                    let mut inside = ui.new_child(UiBuilder::new().max_rect(rest).id_salt("body"));
                    inside.shrink_clip_rect(rest.expand2(vec2(4.0, 0.0)));
                    body(app, &mut inside);
                    edge(app, ui, panel, room, room.center().x > page_side);
                });
            })
        };
        on_own_layer(&ctx, draw);
    });
}

/// The heading row: Back, the panel's icon and name, its own buttons and its menu.
fn heading(app: &mut PdfCraftApp, ui: &mut Ui, panel: PanelId, title: &str) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEADING_H), Sense::hover());
    let mut end = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::right_to_left(Align::Center)).id_salt("heading-end"));
    match panel {
        // Its menu stands after its title.
        PanelId::Tools => {}
        _ => {
            side_panels::panel_menu(app, &mut end, panel);
            match panel {
                PanelId::Bookmarks => super::bookmarks::header(app, &mut end),
                PanelId::Comments => side_panels::comments_header(app, &mut end),
                _ => {}
            }
        }
    }
    let left = Rect::from_min_max(row.min, pos2((end.min_rect().left() - 4.0).max(row.left()), row.bottom()));
    let mut start = ui.new_child(UiBuilder::new().max_rect(left).layout(Layout::left_to_right(Align::Center)).id_salt("heading"));
    start.spacing_mut().item_spacing.x = 6.0;
    let mut icon = if side_panels::carries_navigation_tiles_id(panel) { "tb-compass" } else { side_panels::panel_icon(panel) };
    if panel == PanelId::Tools {
        if app.left == LeftPanel::CalculationOrder {
            crate::calc_order_ui::header(&mut start);
        } else if super::tools::back_to_all_tools(app) {
            IconButton::command(IconSpec::svg(IconId::new("tb-chevron-left")), CommandRef::new("tools.all"))
                .label(crate::commands::control_label("tools.all"))
                .show(&mut start);
        }
        icon = match side_panels::tools_shown(app) {
            LeftPanel::Tool(id) => crate::chrome::ribbon::group_icon(id),
            _ => "tb-layout-grid",
        };
    }
    Icon::new(IconSpec::svg(IconId::new(icon))).show(&mut start);
    let ink = kit::Colors::of(&start).text;
    let font = FontId::new(13.5, egui::FontFamily::Name("semibold".into()));
    let menu = panel == PanelId::Tools && app.left != LeftPanel::CalculationOrder;
    start.scope(|ui| {
        ui.set_max_width(ui.available_width() - if menu { MENU_W } else { 0.0 });
        ui.add(egui::Label::new(RichText::new(title).font(font).color(ink)).selectable(false).truncate());
    });
    if menu {
        side_panels::tools_panel_menu(&mut start, app.rail_side == DockSide::Start);
    }
    if panel == PanelId::Comments
        && let Some(counts) = side_panels::comment_counts(app)
    {
        start.add(egui::Label::new(RichText::new(counts).size(11.5).color(ink)).selectable(false).truncate());
    }
}

/// The page-side edge of a panel, `room` the panel: a drag, or an arrow key while it has the focus, resizes both panels.
fn edge(app: &mut PdfCraftApp, ui: &mut Ui, panel: PanelId, room: Rect, on_right: bool) {
    let x = if on_right { room.left() } else { room.right() };
    let at = Rect::from_x_y_ranges(x - 4.0..=x + 4.0, room.top() + 16.0..=room.bottom() - 16.0);
    let mut over = ui.new_child(UiBuilder::new().max_rect(at).id_salt("edge"));
    over.set_clip_rect(at);
    let grip = over.interact(at, over.scope_id().with("grip"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let name = tl!("Resize panels");
    ui.ctx().accesskit_node_builder(grip.id, |node| {
        node.set_role(Role::Splitter);
        node.set_label(name);
    });
    let mut wider = grip.drag_delta().x;
    if grip.has_focus() {
        let filter = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(grip.id, filter));
        wider += ui
            .input(|i| f32::from(i.num_presses(egui::Key::ArrowRight).min(8) as u8) - f32::from(i.num_presses(egui::Key::ArrowLeft).min(8) as u8))
            * KEY_STEP;
    }
    if grip.hovered() || grip.dragged() || grip.has_focus() {
        let line = kit::Colors::of(ui).gold_border;
        over.painter().vline(x, room.top() + 20.0..=room.bottom() - 20.0, Stroke::new(2.0, line));
    }
    if wider != 0.0 {
        let width = app.panel_width.width() + if on_right { -wider } else { wider };
        side_panels::apply(app, Action::resize_column(panel, width.max(side_panels::LEAST_WIDTH)));
        ui.ctx().request_repaint();
    }
}

/// One part of a [`tabs`] strip.
pub(crate) struct Tab {
    /// Its icon's name.
    pub icon: &'static str,
    /// What it is called for assistive technology and in its tooltip.
    pub name: String,
    /// The word under the icon.
    pub short: String,
    pub on: bool,
}

/// KrubOffice's strip of equal parts, an icon over a word in each, the one shown in gold. Returns the part clicked.
pub(crate) fn tabs(ui: &mut Ui, id: Id, parts: &[Tab]) -> Option<usize> {
    const HEIGHT: f32 = 46.0;
    let c = kit::Colors::of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(14), c.track);
    let inner = rect.shrink(3.0);
    let width = inner.width() / parts.len().max(1) as f32;
    let mut picked = None;
    for (i, part) in parts.iter().enumerate() {
        let at = Rect::from_min_size(pos2(inner.left() + width * i as f32, inner.top()), vec2(width, inner.height()));
        let response = ui.interact(at, id.with(i), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, part.on, part.name.as_str()));
        if part.on {
            ui.painter().rect(at, CornerRadius::same(11), c.gold, Stroke::new(1.0, c.gold_border), StrokeKind::Inside);
        } else if response.hovered() || response.has_focus() {
            ui.painter().rect_stroke(at, CornerRadius::same(11), Stroke::new(1.0, c.gold_border), StrokeKind::Inside);
        }
        let icon = Rect::from_center_size(pos2(at.center().x, at.top() + 13.0), vec2(20.0, 20.0));
        let mut spot =
            ui.new_child(UiBuilder::new().max_rect(icon).layout(Layout::centered_and_justified(egui::Direction::TopDown)).id_salt((id, i)));
        Icon::new(IconSpec::svg(IconId::new(part.icon))).show(&mut spot);
        let size = kit::fit_size(ui, &part.short, 11.0, width - 6.0);
        let family = if part.on { egui::FontFamily::Name("semibold".into()) } else { egui::FontFamily::Proportional };
        ui.painter().text(pos2(at.center().x, at.bottom() - 2.0), egui::Align2::CENTER_BOTTOM, &part.short, FontId::new(size, family), c.text);
        if response.on_hover_text(part.name.as_str()).clicked() {
            picked = Some(i);
        }
    }
    picked
}
