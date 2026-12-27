//! Side panes: Navigation (headings, pages, search results), Clipboard, Styles, Style Inspector,
//! Accessibility and Alt Text (see `a11y_pane`), Restrict Editing ([`crate::restrict_pane`]) and
//! Comments.

use egui::{Rect, Stroke, Ui, vec2};
use krub_glass::Place;
use serde_json::{Value, json};
use wordcraft_doc::{Pos, StoryRef};

use crate::WordApp;
use crate::theme::{Tokens, regular, semibold};

/// The side panels, floating over the canvas (owner, 2026-12-23). Drawn before the page, which
/// makes room for them ([`krub_glass::Sides`]), but on layers above it.
pub fn show(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    crate::object_pane::follow_text_pane(app, &ctx, None);
    make_room(app, &ctx);
    left_panel(app, ui);
    right_dock(app, ui);
    let diagram = right_active(&ctx) == Some("smartArt") && !right_collapsed(&ctx);
    crate::object_pane::follow_text_pane(app, &ctx, Some(diagram));
    // Clipboard sits beside Navigation, on its side.
    let nav_right = app.ui.panels_swapped;
    if let Some(place) = place(app, ui, "clipboard_pane", nav_right, app.session.view.clipboard_pane) {
        side_pane(app, ui, place, clipboard);
    }
}

/// The right panel's panes: id, icon, name (UI experiment, branch `ui-pages-layout`,
/// 2026-11-23). `text` and `page` are always there; the object panes while their object is
/// selected; the tools while turned on.
const RIGHT: [(&str, &str, &str); 17] = [
    ("text", "fontcolor", "Text"),
    ("page", "margins", "Page"),
    ("headerFooter", "header", "Header & Footer"),
    ("table", "table", "Table"),
    ("picture", "picture", "Picture"),
    ("smartArt", "smartArt", "Diagram"),
    ("shape", "shapes", "Shape"),
    ("chart", "chart", "Chart"),
    ("styles", "stylesPane", "Styles"),
    ("lists", "toc", "Table of Contents"),
    ("inspector", "styles", "Style Inspector"),
    ("accessibility", "accessibility", "Accessibility"),
    ("altText", "altText", "Alt Text"),
    ("restrict", "restrict", "Restrict Editing"),
    ("comments", "comment", "Comments"),
    ("stamps", "stamp", "Stamp"),
    ("selection", "selectionPane", "Selection"),
];

/// The tools: they open in the right panel from their command or the title menu, with ×.
const TOOLS: [&str; 8] = ["lists", "inspector", "accessibility", "altText", "restrict", "comments", "stamps", "selection"];

/// The right-hand panes open now, in [`RIGHT`]'s order. Every object pane's `wanted` runs each
/// frame (they remember whether they were showing).
fn right_open(app: &WordApp, ctx: &egui::Context) -> Vec<&'static str> {
    let v = &app.session.view;
    let on = [
        true,
        true,
        crate::hf_pane::wanted(app, ctx),
        crate::table_pane::wanted(app, ctx),
        crate::object_pane::picture_wanted(app, ctx),
        crate::object_pane::smart_art_wanted(app, ctx),
        crate::object_pane::shape_wanted(app, ctx),
        crate::object_pane::chart_wanted(app, ctx),
        v.styles_pane,
        app.lists_pane.open,
        v.style_inspector,
        v.accessibility_pane,
        v.alt_text_pane,
        app.restrict.open,
        v.comments_pane,
        app.stamp_pane,
        app.selection_pane,
    ];
    RIGHT.iter().zip(on).filter(|(_, on)| *on).map(|((id, _, _), _)| *id).collect()
}

/// The pane the right panel shows.
pub fn right_active(ctx: &egui::Context) -> Option<&'static str> {
    ctx.data(|d| d.get_temp::<Option<&'static str>>(egui::Id::new("right_dock_active"))).flatten()
}

/// Whether the right panel is hidden. At launch File › Options › Show at start sets it (SIDE.2).
const COLLAPSED: &str = "krub_side_dock_collapsed";

/// The object panes, which open by themselves while their object is selected.
const OBJECT_PANES: [&str; 6] = ["headerFooter", "table", "picture", "smartArt", "shape", "chart"];

/// Whether the right panel is hidden: as last chosen (at launch, as Show at start says), or until then shown (owner, 2026-11-29:
/// the right panel appears by default), except on a narrow window (a phone, a small browser
/// tab) where it would cover the page and the status bar.
pub fn right_collapsed(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.get_persisted::<bool>(egui::Id::new(COLLAPSED))).unwrap_or_else(|| ctx.content_rect().width() < 900.0)
}

/// Hide (`true`) or show the right panel.
pub fn set_right_collapsed(ctx: &egui::Context, collapsed: bool) {
    ctx.data_mut(|d| d.insert_persisted(egui::Id::new(COLLAPSED), collapsed));
}

/// Set the side panels as File › Options › General › Show at start says (SIDE.2): at launch, and
/// when the setting changes. At launch a window under 900 pt wide starts with neither, so the
/// page and the status bar have the room.
pub(crate) fn show_at_start(app: &mut WordApp, ctx: &egui::Context) {
    let narrow = ctx.content_rect().width() < 900.0;
    show_panels(app, ctx, app.ui.startup_panels, narrow);
}

/// Show Navigation and the side panel as `which` says (neither on a `narrow` window).
pub(crate) fn show_panels(app: &mut WordApp, ctx: &egui::Context, which: crate::StartupPanels, narrow: bool) {
    let (nav, side) = which.shows();
    app.session.view.nav_pane = nav && !narrow;
    set_right_collapsed(ctx, !side || narrow);
}

/// Whether the left navigation panel shows: View › Navigation Pane. It starts closed (owner,
/// 2026-11-29) and then follows the user's choice.
pub fn left_shown(app: &mut WordApp, _ctx: &egui::Context) -> bool {
    app.session.view.nav_pane
}

/// Show or hide the left navigation panel as the user would.
#[cfg(test)]
pub(crate) fn set_left_shown(app: &mut WordApp, _ctx: &egui::Context, shown: bool) {
    app.session.view.nav_pane = shown;
}

/// The width of the document column's side panels now shown: (left, right) on the screen.
pub fn panel_widths(app: &WordApp, ctx: &egui::Context) -> (f32, f32) {
    let nav = if app.session.view.nav_pane { PANE_W } else { 0.0 };
    let dock = if right_collapsed(ctx) { 0.0 } else { PANE_W };
    if app.ui.panels_swapped { (dock, nav) } else { (nav, dock) }
}

/// Whether the panel on the screen's `right` side is the side panel (the dock), not Navigation:
/// File › Options › General › Side panels (SIDE.1).
fn dock_on(app: &WordApp, right: bool) -> bool {
    right != app.ui.panels_swapped
}

/// Whether the panel on the screen's `right` (or left) side shows.
fn side_shown(app: &WordApp, ctx: &egui::Context, right: bool) -> bool {
    if dock_on(app, right) { !right_collapsed(ctx) } else { app.session.view.nav_pane }
}

/// Show or hide the panel on the screen's `right` (or left) side, as its bar button does.
pub(crate) fn toggle_side(app: &mut WordApp, ctx: &egui::Context, right: bool) {
    if dock_on(app, right) {
        set_right_collapsed(ctx, !right_collapsed(ctx));
    } else {
        app.session.view.nav_pane = !app.session.view.nav_pane;
    }
}

/// Where the window can't show both panels beside a page at 100%, Navigation gives way by itself
/// (owner, 2026-12-23), on whichever side it is. Navigation's state is never saved.
fn make_room(app: &mut WordApp, ctx: &egui::Context) {
    let page = app.session.layout().pages.first().map_or(595.0, |p| p.w) * crate::canvas::PX_PER_PT;
    let need = page + 2.0 * (PANE_W + krub_glass::GAP);
    let shown = app.session.view.nav_pane;
    app.session.view.nav_pane = app.make_room.step(ctx.content_rect().width(), need, shown, !right_collapsed(ctx));
}

/// The left navigation panel (UI experiment): the full height under the bar, the shared width.
fn left_panel(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let shown = left_shown(app, &ctx);
    let Some(place) = place(app, ui, "left_nav", app.ui.panels_swapped, shown) else { return };
    // Accent colours (owner, 2026-11-24: style A, side panels batch 1).
    side_pane(app, ui, place, |app, ui| krub_icons::tabler_colour::with_colour(&ctx, true, || nav(app, ui)));
}

/// The pane the right panel picks by itself: Page on Design and Layout, otherwise the selected
/// object's pane, otherwise Text.
fn auto_pane(app: &WordApp, open: &[&'static str]) -> &'static str {
    if matches!(app.ui.tab.as_str(), "Design" | "Layout") {
        return "page";
    }
    OBJECT_PANES.iter().copied().find(|id| open.contains(id)).unwrap_or("text")
}

/// The right panel (UI experiment, branch `ui-pages-layout`, 2026-11-23): the full height under
/// the bar, one pane at a time at the shared width. It picks its pane by itself
/// ([`auto_pane`]); its title is a menu to pick another (the selection's, Page, or a tool); a
/// tool that is turned on (Comments, Accessibility…) comes to the front and × closes it.
fn right_dock(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let id_of = |k: &str| egui::Id::new(("right_panel", k));
    let open = right_open(app, &ctx);
    let prev_open: Vec<&'static str> = ctx.data(|d| d.get_temp(id_of("open"))).unwrap_or_default();
    let auto = auto_pane(app, &open);
    let prev_auto: Option<&'static str> = ctx.data(|d| d.get_temp(id_of("auto")));
    let mut active: &'static str = right_active(&ctx).unwrap_or(auto);
    // The Stamp pane stays while a stamp it put in is selected (that would show the Shape pane), and
    // the Selection pane while its objects are.
    if prev_auto != Some(auto) && !matches!(active, "stamps" | "selection") {
        active = auto;
    }
    // A tool turned on (its command, the title menu) comes to the front; Styles opens Text's
    // Styles tab.
    for id in open.iter().copied().filter(|id| !prev_open.contains(id)) {
        if TOOLS.contains(&id) {
            active = id;
            // Insert › Stamp and Show Comments show the panel if it was hidden.
            if matches!(id, "stamps" | "comments" | "selection") {
                set_right_collapsed(&ctx, false);
            }
        } else if id == "styles" {
            active = "text";
            ctx.data_mut(|d| d.insert_temp(id_of("sub_text"), "styles"));
            set_right_collapsed(&ctx, false);
        }
    }
    // Save as Stamp… (STAMP.4) brings the Stamp pane to the front, the panel shown.
    if app.stamp_save_focus && open.contains(&"stamps") {
        active = "stamps";
        set_right_collapsed(&ctx, false);
    }
    // New Comment (when balloons aren't shown) brings the Comments pane to the front, the panel shown.
    if app.comment_focus.is_some() && open.contains(&"comments") {
        active = "comments";
        set_right_collapsed(&ctx, false);
    }
    if !open.contains(&active) || (OBJECT_PANES.contains(&active) && active != auto && !matches!(auto, "page")) {
        active = auto;
    }
    ctx.data_mut(|d| {
        d.insert_temp(id_of("open"), open.clone());
        d.insert_temp(id_of("auto"), auto);
        d.insert_temp(egui::Id::new("right_dock_active"), Some(active));
    });
    // The Styles pane's flag means "Styles was asked for": read once above, then let go.
    app.session.view.styles_pane = false;
    let Some(place) = place(app, ui, "right_dock", !app.ui.panels_swapped, !right_collapsed(&ctx)) else { return };
    // Accent colours (owner, 2026-11-24/25: style A, side panels batches 1–3): everything the
    // right panel draws, its title row and menu included.
    side_pane(app, ui, place, |app, ui| {
        krub_icons::tabler_colour::with_colour(&ctx, true, || {
            title_row(app, ui, active, auto, &open);
            ui.data_mut(|d| d.insert_temp(egui::Id::new(IN_PANEL), true));
            match active {
                "text" | "page" => {
                    let tabs: &[(&str, &str, &str)] = if active == "text" {
                        &[("styles", "stylesPane", "Styles"), ("text", "fontcolor", "Text"), ("paragraph", "pilcrow", "Paragraph")]
                    } else {
                        &[("page", "margins", "Page"), ("design", "palette", "Design")]
                    };
                    let key = id_of(if active == "text" { "sub_text" } else { "sub_page" });
                    let mut sub: &'static str = ui.data(|d| d.get_temp(key)).unwrap_or(tabs[0].0);
                    let segments: Vec<krub_icons::pane_ui::Segment> =
                        tabs.iter().map(|(_, icon, l)| krub_icons::pane_ui::Segment { icon, label: tl!(l).to_string() }).collect();
                    let mut idx = tabs.iter().position(|(k, _, _)| *k == sub).unwrap_or(0);
                    if krub_icons::pane_ui::segmented_at(ui, key.with("seg"), &segments, &mut idx)
                        && let Some((k, _, _)) = tabs.get(idx)
                    {
                        sub = k;
                    }
                    ui.data_mut(|d| d.insert_temp(key, sub));
                    crate::widgets::set_compact(ui.ctx(), true);
                    match sub {
                        "styles" => styles(app, ui),
                        "text" => crate::format_panes::text(app, ui),
                        "paragraph" => crate::format_panes::paragraph(app, ui),
                        "design" => crate::format_panes::design(app, ui),
                        _ => crate::format_panes::page(app, ui),
                    }
                    crate::widgets::set_compact(ui.ctx(), false);
                }
                "headerFooter" => crate::hf_pane::show(app, ui),
                "table" => crate::table_pane::show(app, ui),
                "picture" => crate::object_pane::show_picture(app, ui),
                "smartArt" => crate::object_pane::show_smart_art(app, ui),
                "shape" => crate::object_pane::show_shape(app, ui),
                "chart" => crate::object_pane::show_chart(app, ui),
                "lists" => crate::lists_pane::show(app, ui),
                "inspector" => inspector(app, ui),
                "accessibility" => crate::a11y_pane::accessibility(app, ui),
                "altText" => crate::a11y_pane::alt_text(app, ui),
                "stamps" => crate::stamp_pane::show(app, ui),
                "selection" => crate::selection_pane::show(app, ui),
                "restrict" => crate::restrict_pane::show(app, ui),
                _ => comments(app, ui),
            }
            ui.data_mut(|d| d.insert_temp(egui::Id::new(IN_PANEL), false));
        })
    });
}

/// Set while the right panel draws a pane: [`header`] draws nothing there (the panel's title row
/// names the pane and closes a tool).
const IN_PANEL: &str = "krub_in_right_panel";
/// Set by the title row's ×: the pane's own [`header`] reports the close.
const CLOSE: &str = "krub_right_panel_close";

/// The right panel's title row: the pane's name as a menu of the panes there are to show, and
/// × for a tool.
fn title_row(app: &mut WordApp, ui: &mut Ui, active: &'static str, auto: &'static str, open: &[&'static str]) {
    let t = Tokens::get(ui.ctx());
    let entry = |id: &str| RIGHT.iter().find(|(k, _, _)| *k == id).copied();
    let (_, icon, name) = entry(active).unwrap_or(("text", "fontcolor", "Text"));
    let selection = if auto == "page" { OBJECT_PANES.iter().copied().find(|id| open.contains(id)).unwrap_or("text") } else { auto };
    let mut pick: Option<&'static str> = None;
    ui.horizontal(|ui| {
        let label = tl!(name);
        let galley = ui.painter().layout_no_wrap(label.to_string(), semibold(15.0), t.text);
        let w = galley.size().x + 20.0 + 8.0 + crate::widgets::DROPDOWN + 10.0;
        let (r, resp) = ui.allocate_exact_size(vec2(w, 28.0), egui::Sense::click());
        if resp.hovered() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)) {
            ui.painter().rect_filled(r, 5.0, t.hover);
        }
        crate::icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(egui::pos2(r.min.x + 13.0, r.center().y), vec2(18.0, 18.0)),
            icon,
            t.icon,
            t.accent,
        );
        let gs = galley.size();
        ui.painter().galley(egui::pos2(r.min.x + 26.0, r.center().y - gs.y / 2.0), galley, t.text);
        let d = crate::widgets::DROPDOWN;
        crate::icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(egui::pos2(r.max.x - 5.0 - d / 2.0, r.center().y), vec2(d, d)),
            "dropdown",
            t.icon,
            t.icon,
        );
        let resp = resp.on_hover_text(tl!("Choose what this panel shows"));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{label}, {}", tl!("panel menu"))));
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(230.0);
            let item = |ui: &mut Ui, id: &'static str, pick: &mut Option<&'static str>| {
                let Some((_, icon, name)) = entry(id) else { return };
                if crate::ribbon::menu_icon_button(ui, icon, tl!(name), "", true, id == active).clicked() {
                    *pick = Some(id);
                    ui.close();
                }
            };
            let heading = |ui: &mut Ui, text: &str| {
                ui.label(egui::RichText::new(tl!(text)).small().color(t.text_dim));
            };
            heading(ui, "This selection");
            item(ui, selection, &mut pick);
            ui.separator();
            heading(ui, "The whole document");
            item(ui, "page", &mut pick);
            ui.separator();
            heading(ui, "Tools");
            for id in ["comments", "selection", "stamps", "accessibility", "inspector", "lists", "restrict"] {
                item(ui, id, &mut pick);
            }
        });
        if TOOLS.contains(&active) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::widgets::icon_button(ui, "close", tl!("Close")).clicked() {
                    ui.data_mut(|d| d.insert_temp(egui::Id::new(CLOSE), true));
                }
            });
        }
    });
    ui.add_space(6.0);
    if let Some(id) = pick {
        match id {
            "comments" => app.session.view.comments_pane = true,
            "accessibility" => app.session.view.accessibility_pane = true,
            "inspector" => app.session.view.style_inspector = true,
            "lists" => app.lists_pane.open = true,
            "restrict" => app.restrict.open = true,
            "stamps" => app.stamp_pane = true,
            "selection" => app.selection_pane = true,
            _ => {}
        }
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("right_dock_active"), Some(id)));
    }
}

/// The show/hide button for the panel on the screen's left or `right` side, for the bar
/// (original artwork): a window with that side's panel marked off, filled while the panel shows.
/// Its label names the panel there (Navigation or the side panel, as File › Options › General ›
/// Side panels puts them). Returns whether it was clicked; [`toggle_side`] acts on it.
pub(crate) fn panel_toggle(ui: &mut Ui, app: &WordApp, right: bool) -> bool {
    let tok = Tokens::of(ui);
    let (hover, ink) = (tok.hover, tok.text);
    let shown = side_shown(app, ui.ctx(), right);
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 5.0, hover);
    }
    let s = 20.0 / 24.0;
    let o = r.center() - vec2(10.0, 10.0);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    let stroke = Stroke::new(1.5, ink);
    let window = egui::Rect::from_min_max(at(3.0, 5.0), at(21.0, 19.0));
    let (x0, x1) = if right { (15.0, 21.0) } else { (3.0, 9.0) };
    if shown {
        ui.painter().rect_filled(egui::Rect::from_min_max(at(x0, 5.0), at(x1, 19.0)), 1.5, ink.gamma_multiply(0.55));
    }
    ui.painter().rect_stroke(window, 2.0, stroke, egui::StrokeKind::Middle);
    let edge = if right { 15.0 } else { 9.0 };
    ui.painter().line_segment([at(edge, 5.0), at(edge, 19.0)], stroke);
    let label = match (dock_on(app, right), shown) {
        (false, true) => tl!("Hide Navigation Panel"),
        (false, false) => tl!("Show Navigation Panel"),
        (true, true) => tl!("Hide Side Panel"),
        (true, false) => tl!("Show Side Panel"),
    };
    let resp = resp.on_hover_text(label);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, shown, label));
    resp.clicked()
}

/// Every side panel's width (owner, 2026-11-15): one width for all of them, so switching panes
/// never changes it. UI experiment (2026-11-23): fixed, no drag handle.
pub const PANE_W: f32 = 280.0;

/// The shared pane width.
pub fn pane_width(_ctx: &egui::Context) -> f32 {
    PANE_W
}

/// The side panels' names, which are also their layers' ids.
const PANELS: [&str; 3] = ["left_nav", "right_dock", "clipboard_pane"];

/// Where the panel `id` lies on the screen now; `None` while hidden.
pub fn pane_rect(ctx: &egui::Context, id: &'static str) -> Option<Rect> {
    krub_glass::pane_rect(ctx, id)
}

/// Whether `pos` is over a side panel (the gap around a panel belongs to the page).
pub fn is_panel_point(ctx: &egui::Context, pos: egui::Pos2) -> bool {
    krub_glass::is_panel_point(ctx, &PANELS, pos)
}

/// Find the place of the panel `name` on the screen's left or `right`, `shown` or not, sliding
/// when that changes; the page gets the room beside it ([`krub_glass::Sides`]). `None` when nothing of it
/// shows.
fn place(app: &mut WordApp, ui: &Ui, name: &'static str, right: bool, shown: bool) -> Option<Place> {
    // The canvas's part of the window, from the ribbon's lower edge down.
    let mut room = ui.available_rect_before_wrap();
    room.min.y += crate::ribbon::canvas_overlay_height(app);
    let animate = app.animations_on();
    app.canvas.sides.place(ui.ctx(), room, krub_glass::Spec { name, right, width: PANE_W, shown, animate })
}

/// A side panel of the shared width ([`PANE_W`]) at `place`: a rounded sheet of glass over the
/// page. It takes every click, drag and turn of the wheel on it.
fn side_pane(app: &mut WordApp, ui: &Ui, place: Place, add: impl FnOnce(&mut WordApp, &mut Ui)) {
    let (glass, opacity) = (app.glass.clone(), app.ui.glass_opacity);
    glass.float(ui.ctx(), place, opacity, egui::Margin::same(10), |ui| {
        krub_icons::kit::draw_on_glass(ui, |ui| crate::table_pane::faces(ui, |ui| add(app, ui)));
    });
}

/// A press on the ribbon or a side panel brings its layer to the front, over an open window (Find
/// and Replace, say): put the windows back above it.
pub(crate) fn keep_windows_above(ctx: &egui::Context, dialog: bool) {
    let [nav, dock, clipboard] = PANELS.map(krub_glass::pane_id);
    let chrome = [nav, dock, clipboard, egui::Id::new("liquid_glass_chrome"), egui::Id::new("liquid_glass_ribbon")];
    // The File panel above those, and an open dialog above the panel.
    krub_glass::keep_windows_above(ctx, &chrome);
    if dialog {
        let [a, b, c, d, e] = chrome;
        krub_glass::keep_windows_above(
            ctx,
            &[a, b, c, d, e, krub_glass::pane_id(crate::file_panel::SETTINGS), krub_glass::pane_id(crate::file_panel::PAGE)],
        );
    }
}

pub(crate) fn header(ui: &mut Ui, title: &str) -> bool {
    if ui.data(|d| d.get_temp::<bool>(egui::Id::new(IN_PANEL))).unwrap_or(false) {
        // In the right panel: its title row names the pane; its × closes a tool.
        return ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::new(CLOSE))).unwrap_or(false);
    }
    let icon = RIGHT.iter().find(|(_, _, name)| *name == title).map_or("paste", |(_, icon, _)| icon);
    let close = krub_icons::parts::title(ui, icon, egui::RichText::new(tl!(title)).font(semibold(15.0)), Some(tl!("Close")));
    ui.add_space(4.0);
    close
}

/// The views of the Navigation pane: key, icon, name.
const NAV_TABS: [(&str, &str, &str); 4] =
    [("headings", "chartTitle", "Headings"), ("pages", "onePage", "Pages"), ("objects", "shapes", "Objects"), ("results", "find", "Results")];

/// The Navigation pane: search, then the headings, pages, objects or found places.
fn nav(app: &mut WordApp, ui: &mut Ui) {
    // No ×: the navigation panel hides from the bar's button and View › Navigation Pane.
    krub_icons::parts::title(ui, "navPane", egui::RichText::new(tl!("Navigation")).font(semibold(15.0)), None);
    ui.add_space(4.0);
    let qid = egui::Id::new("nav_query");
    let mut q = ui.data(|d| d.get_temp::<String>(qid)).unwrap_or_default();
    // Ctrl+F with text selected searches for it, as Word does (a selection within one line).
    let focus = std::mem::take(&mut app.nav_search_focus);
    let picked = focus.then(|| app.session.selected_text()).filter(|t| !t.is_empty() && !t.contains(['\n', '\r']) && t.chars().count() <= 255);
    if let Some(t) = &picked {
        q = t.clone();
    }
    let r = krub_icons::kit::search_box(ui, egui::Id::new("nav_search"), tl!("Search document"), &mut q);
    if focus {
        // Focused with its text selected, so typing replaces it.
        r.request_focus();
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(q.chars().count()));
        let mut state = egui::TextEdit::load_state(ui.ctx(), r.id).unwrap_or_default();
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), r.id);
    }
    if r.changed() || picked.is_some() {
        ui.data_mut(|d| d.insert_temp(qid, q.clone()));
        if !q.is_empty() {
            let _ = app.session.run("edit.find", &json!({"text": q}));
        } else {
            app.session.find.results.clear();
            app.session.find.results_for = None;
        }
    }
    ui.add_space(4.0);
    // The four views as one row of choices.
    let segments = NAV_TABS.map(|(_, icon, l)| krub_icons::pane_ui::Segment { icon, label: tl!(l).to_string() });
    let mut idx = NAV_TABS.iter().position(|(k, _, _)| *k == app.ui.nav_tab).unwrap_or(0);
    if krub_icons::pane_ui::segmented_at(ui, egui::Id::new("nav_tabs"), &segments, &mut idx)
        && let Some((k, _, _)) = NAV_TABS.get(idx)
    {
        app.ui.nav_tab = (*k).into();
    }
    ui.add_space(4.0);
    if app.ui.nav_tab == "pages" {
        pages_columns_toggle(app, ui);
    }
    let list = egui::ScrollArea::vertical().id_salt(("nav_list", app.ui.nav_tab.as_str())).auto_shrink([false, true]);
    list.show(ui, |ui| match app.ui.nav_tab.as_str() {
        "pages" => page_thumbnails(app, ui),
        "objects" => navigation_objects(app, ui),
        "results" => found_places(app, ui, &q),
        _ => {
            let caret = app.session.sel.focus.clone();
            let mut current: Option<usize> = None;
            let mut items = Vec::new();
            // Each heading's list number as the page shows it (`1.1.`), from the layout.
            let numbers: std::collections::HashMap<wordcraft_doc::Path, String> = app
                .session
                .layout()
                .pages
                .iter()
                .flat_map(|pg| &pg.items)
                .filter_map(|it| match it {
                    wordcraft_layout::Placed::Lines { story: StoryRef::Body, path, para, l0: 0, .. } => {
                        para.label.as_ref().map(|l| (path.clone(), l.text.trim().to_string())).filter(|(_, t)| !t.is_empty())
                    }
                    _ => None,
                })
                .collect();
            for path in app.session.doc.para_paths(StoryRef::Body) {
                let Some(p) = app.session.doc.para(StoryRef::Body, &path) else { continue };
                let rp = app.session.doc.styles.resolve_para(&p.props);
                if let Some(lv) = rp.outline_level {
                    let txt = p.plain_text().trim().to_string();
                    if txt.is_empty() || rp.style.starts_with("TOC") {
                        continue;
                    }
                    if path <= caret.path {
                        current = Some(items.len());
                    }
                    // Numbered headings show their number, as on the page.
                    let txt = match numbers.get(&path) {
                        Some(n) => format!("{n} {txt}"),
                        None => txt,
                    };
                    items.push((path, lv, txt));
                }
            }
            if items.is_empty() {
                krub_icons::kit::caption(ui, tl!("Create an interactive outline of your document.\n\nIt's a great way to keep track of where you are or quickly move your content around.\n\nTo get started, go to the Home tab and apply Heading styles to the headings in your document."));
            }
            // Headings fold like Word's: a triangle before each heading with subheadings hides
            // or shows them. Remembered per open document for this run, by heading key.
            let fold_id = egui::Id::new(("nav_collapsed", app.session.document_id()));
            let mut collapsed: std::collections::HashSet<String> = ui.data(|d| d.get_temp(fold_id)).unwrap_or_default();
            let keys = heading_keys(&items);
            let levels: Vec<u8> = items.iter().map(|(_, lv, _)| *lv).collect();
            let visible = visible_headings(&levels, &keys, &collapsed);
            // The caret's heading folded away: mark its nearest visible parent, as Word does.
            let current = current.map(|c| (0..=c).rev().find(|&j| visible.get(j) == Some(&true)).unwrap_or(c));
            let mut changed = false;
            for (i, (path, lv, txt)) in items.into_iter().enumerate() {
                if visible.get(i) != Some(&true) {
                    continue;
                }
                let has_children = levels.get(i + 1).is_some_and(|&next| next > lv);
                let key = keys.get(i).cloned().unwrap_or_default();
                let fold = has_children.then(|| collapsed.contains(&key));
                let (resp, toggled) = nav_heading(ui, lv, &txt, current == Some(i), fold);
                if toggled {
                    if !collapsed.remove(&key) {
                        collapsed.insert(key.clone());
                    }
                    changed = true;
                }
                resp.context_menu(|ui| {
                    if menu_line(ui, "outlineExpand", tl!("Expand All")) {
                        collapsed.clear();
                        changed = true;
                        ui.close();
                    }
                    if menu_line(ui, "outlineCollapse", tl!("Collapse All")) {
                        collapsed = (0..levels.len())
                            .filter(|&j| levels.get(j + 1).zip(levels.get(j)).is_some_and(|(n, l)| n > l))
                            .filter_map(|j| keys.get(j).cloned())
                            .collect();
                        changed = true;
                        ui.close();
                    }
                });
                if resp.clicked() {
                    let _ = app.run("caret.set", json!({"pos": Pos { story: StoryRef::Body, path, off: 0 }}));
                    // Align the chosen heading's page immediately against this pane, rather
                    // than the indeterminate minimum movement from scroll_to_rect.
                    app.canvas.nav_to_caret = true;
                    app.canvas.scroll_to_caret = false;
                    app.canvas.want_focus = true;
                }
            }
            if changed {
                ui.data_mut(|d| d.insert_temp(fold_id, collapsed));
            }
        }
    });
}

/// The page each of `at` is on, by the number the page shows. Finding a place means laying out up to
/// it, so the answers are kept, under `key`, until the document or the list (`of`) changes.
fn page_numbers(app: &mut WordApp, ui: &Ui, key: &str, of: &str, at: &[Pos]) -> std::sync::Arc<Vec<String>> {
    type Kept = ((u64, u64, usize, String), std::sync::Arc<Vec<String>>);
    let stamp = (app.session.document_id(), app.session.rev(), at.len(), of.to_string());
    let id = egui::Id::new(("nav_page_numbers", key));
    if let Some((s, v)) = ui.data(|d| d.get_temp::<Kept>(id))
        && s == stamp
    {
        return v;
    }
    let layout = app.session.layout();
    let formats: Vec<wordcraft_doc::section::NumFormat> = app.session.doc.sections().iter().map(|(_, s)| s.page_num_format).collect();
    let number = |pos: &Pos| layout.page_of(pos).and_then(|i| layout.pages.get(i)).map(|p| page_number(p, &formats)).unwrap_or_default();
    let v = std::sync::Arc::new(at.iter().map(number).collect::<Vec<_>>());
    ui.data_mut(|d| d.insert_temp::<Kept>(id, (stamp, v.clone())));
    v
}

/// A page's number as its footer shows it (`ก`, `ii`, `1` after a restart).
fn page_number(page: &wordcraft_layout::Page, formats: &[wordcraft_doc::section::NumFormat]) -> String {
    let text = formats.get(page.section).copied().unwrap_or_default().format(page.number);
    if text.trim().is_empty() { page.number.to_string() } else { text }
}

/// Navigation › Results: how many places the search found, and each with the text around it, the match
/// marked, and its page.
fn found_places(app: &mut WordApp, ui: &mut Ui, query: &str) {
    // Searched again after an edit, so deleted text never lingers here.
    let results = app.session.find_results().to_vec();
    if results.is_empty() && query.is_empty() {
        krub_icons::kit::caption(ui, tl!("Type in the box above to find text in the document."));
        return;
    }
    krub_icons::kit::caption(ui, &crate::i18n::fmt(tl!("{n} found"), &[("n", &results.len().to_string())]));
    let starts: Vec<Pos> = results.iter().take(500).map(|(a, _)| a.clone()).collect();
    let pages = page_numbers(app, ui, "results", query, &starts);
    let caret = app.session.sel.ordered();
    for (i, (a, b)) in results.iter().take(500).enumerate() {
        let Some(p) = app.session.doc.para_at(a) else { continue };
        let from = p.clamp(a.off.saturating_sub(30));
        let to = p.clamp((b.off + 40).min(p.len()));
        let pre = p.text.get(from..a.off).unwrap_or("");
        let hit = p.text.get(a.off..b.off).unwrap_or("");
        let post = p.text.get(b.off..to).unwrap_or("");
        let mut job = egui::text::LayoutJob::default();
        let color = krub_icons::kit::Colors::of(ui).text;
        let fmt = egui::TextFormat { font_id: regular(12.0), color, ..Default::default() };
        job.append(pre, 0.0, fmt.clone());
        // The match is marked the way Find marks it on the page, per theme (#656).
        let mark = Tokens::get(ui.ctx()).find_highlight;
        job.append(hit, 0.0, egui::TextFormat { font_id: semibold(12.0), background: mark, ..fmt.clone() });
        job.append(post, 0.0, fmt);
        let said = format!("{pre}{hit}{post}");
        let page = pages.get(i).map_or("", String::as_str);
        let on = caret.0 == *a && caret.1 == *b;
        if krub_icons::parts::ListRow::new(&said).job(job).right(page).lines(3).on(on).show(ui).response.clicked() {
            let _ = app.run("select.range", json!({"anchor": a, "focus": b}));
        }
    }
}

/// A line of a right-click menu, its icon before its name; whether it was clicked.
fn menu_line(ui: &mut Ui, icon: &str, name: &str) -> bool {
    krub_icons::kit::menu_item(ui, krub_icons::kit::Pic::Named(icon), name, false).clicked()
}

/// A key for each heading that survives edits elsewhere: its level, text and which repeat of
/// that text it is, so folding stays put while the document changes around it.
fn heading_keys(items: &[(wordcraft_doc::Path, u8, String)]) -> Vec<String> {
    let mut seen: std::collections::HashMap<(u8, &str), usize> = std::collections::HashMap::new();
    items
        .iter()
        .map(|(_, lv, txt)| {
            let n = seen.entry((*lv, txt.as_str())).or_insert(0);
            *n += 1;
            format!("{lv}\u{1}{txt}\u{1}{n}")
        })
        .collect()
}

/// Which headings show: a heading hides while any heading above it at a lower level (its
/// parent, grandparent…) is folded.
fn visible_headings(levels: &[u8], keys: &[String], collapsed: &std::collections::HashSet<String>) -> Vec<bool> {
    let mut out = Vec::with_capacity(levels.len());
    // The level of the folded heading currently hiding what follows, if any.
    let mut hidden_under: Option<u8> = None;
    for (i, &lv) in levels.iter().enumerate() {
        if hidden_under.is_some_and(|h| lv <= h) {
            hidden_under = None;
        }
        let show = hidden_under.is_none();
        out.push(show);
        if show && keys.get(i).is_some_and(|k| collapsed.contains(k)) {
            hidden_under = Some(lv);
        }
    }
    out
}

/// Navigate to body tables, pictures, drawings and bookmarks using their document positions.
fn navigation_objects(app: &mut WordApp, ui: &mut Ui) {
    let mut tables = Vec::new();
    let mut figures = Vec::new();
    let mut drawings = Vec::new();
    let mut seen_tables = std::collections::HashSet::new();
    for path in app.session.doc.para_paths(StoryRef::Body) {
        for len in (1..path.0.len()).step_by(3) {
            let Some(prefix) = path.0.get(..len) else { continue };
            let table = wordcraft_doc::Path(prefix.to_vec());
            if app.session.doc.table(StoryRef::Body, &table).is_some() && seen_tables.insert(table) {
                tables.push((format!("{} {}", tl!("Table"), tables.len() + 1), Pos { story: StoryRef::Body, path: path.clone(), off: 0 }));
            }
        }
        let Some(p) = app.session.doc.para(StoryRef::Body, &path) else { continue };
        for off in p.object_offsets() {
            let (items, label, alt) = match p.object_at(off) {
                Some(wordcraft_doc::InlineObject::Image { alt, .. }) => (&mut figures, "Image", Some(alt.as_str())),
                Some(wordcraft_doc::InlineObject::Graphic { alt, .. }) => (&mut drawings, "Drawing", Some(alt.as_str())),
                Some(wordcraft_doc::InlineObject::Shape { .. } | wordcraft_doc::InlineObject::Group { .. }) => (&mut drawings, "Drawing", None),
                _ => continue,
            };
            let name = alt.filter(|s| !s.trim().is_empty()).map(str::to_string).unwrap_or_else(|| format!("{} {}", tl!(label), items.len() + 1));
            items.push((name, Pos { story: StoryRef::Body, path: path.clone(), off }));
        }
    }
    let bookmarks = app.session.doc.bookmarks();
    let caret = app.session.sel.ordered().0;
    for (label, icon, items) in
        [("Tables", "table", tables), ("Images", "picture", figures), ("Drawing Objects", "shapes", drawings), ("Bookmarks", "bookmark", bookmarks)]
    {
        let title = format!("{} ({})", tl!(label), items.len());
        krub_icons::pane_ui::section(ui, egui::Id::new(("nav_objects", label)), &title, true, |ui| {
            if items.is_empty() {
                krub_icons::kit::caption(ui, tl!("None in this document"));
                return;
            }
            let places: Vec<Pos> = items.iter().map(|(_, p)| p.clone()).collect();
            let pages = page_numbers(app, ui, label, "", &places);
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, (name, pos)) in items.into_iter().enumerate() {
                let page = pages.get(i).map_or("", String::as_str);
                let row = krub_icons::parts::ListRow::new(&name).pic(krub_icons::kit::Pic::Named(icon)).right(page).on(pos == caret);
                if row.show(ui).response.clicked() {
                    let _ = app.run("caret.set", json!({"pos": pos}));
                    app.canvas.nav_to_caret = true;
                    app.canvas.scroll_to_caret = false;
                    app.canvas.want_focus = true;
                }
            }
        });
    }
}

/// Most page thumbnails rendered in one frame; the rest follow on the next frames, so a long
/// document or an edit that changes many pages never stalls typing.
const THUMBS_PER_FRAME: usize = 2;

/// Rendered page thumbnails, by page index: the page's content key and the texture.
type ThumbCache = std::collections::HashMap<usize, (u64, egui::TextureHandle)>;

/// Navigation › Pages: a small picture of each page with its number, the current page outlined,
/// as in Word. Clicking one goes to that page. Thumbnails are rendered only once scrolled into
/// view and again only when that page's content changes. In two columns ([`two_columns`]) they
/// are shown in spreads, as the pages of a bound report face each other: the first page alone
/// on the right, then each even page on the left of the odd page after it, each numbered at its
/// outer corner.
fn page_thumbnails(app: &mut WordApp, ui: &mut Ui) {
    let l = app.session.layout();
    let cache_id = egui::Id::new("nav_page_thumbs");
    let mut cache: ThumbCache = ui.ctx().data_mut(|d| d.get_temp(cache_id)).unwrap_or_default();
    cache.retain(|i, _| *i < l.pages.len());
    let mut budget = THUMBS_PER_FRAME;
    let mut go = None;
    // Each page's number as its footer shows it (`ก`, `ii`, `1` after a restart).
    let formats: Vec<wordcraft_doc::section::NumFormat> = app.session.doc.sections().iter().map(|(_, s)| s.page_num_format).collect();
    let number = |page: &wordcraft_layout::Page| page_number(page, &formats);
    const GAP: f32 = 8.0;
    let width = ((ui.available_width() - 24.0 - GAP) / 2.0).clamp(40.0, 160.0);
    let facing = two_columns(app, ui.ctx());
    if facing || width >= TWO_UP {
        let indent = ((ui.available_width() - 2.0 * width - GAP) / 2.0).max(0.0);
        for row in if facing { spread_rows(l.pages.len()) } else { reading_rows(l.pages.len()) } {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(indent);
                for (k, slot) in row.into_iter().enumerate() {
                    if k == 1 {
                        ui.add_space(GAP);
                    }
                    let Some(page) = slot.and_then(|i| l.pages.get(i).map(|p| (i, p))) else {
                        ui.add_space(width);
                        continue;
                    };
                    // A landscape page fits its column's width, so it is shorter, not wider.
                    let size = vec2(width, width * page.1.h / page.1.w.max(1.0) + 30.0);
                    let corner = facing.then_some(if k == 0 { egui::Align::Min } else { egui::Align::Max });
                    ui.allocate_ui_with_layout(size, egui::Layout::top_down(corner.unwrap_or(egui::Align::Center)), |ui| {
                        if thumbnail(app, ui, page, width, &number(page.1), corner, &mut cache, &mut budget).is_some_and(|r| r.clicked()) {
                            go = Some(page.0);
                        }
                    });
                }
            });
        }
    } else {
        let width = (ui.available_width() - 40.0).clamp(60.0, 150.0);
        for page in l.pages.iter().enumerate() {
            ui.vertical_centered(|ui| {
                if thumbnail(app, ui, page, width, &number(page.1), None, &mut cache, &mut budget).is_some_and(|r| r.clicked()) {
                    go = Some(page.0);
                }
            });
        }
    }
    if let Some(i) = go {
        let _ = app.run("edit.goto", json!({"page": i + 1}));
    }
    ui.add_space(6.0);
    ui.ctx().data_mut(|d| d.insert_temp(cache_id, cache));
}

/// Where the person's choice of one or two thumbnail columns is remembered.
const TWO_COLUMNS: &str = "krub_nav_pages_two_columns";

/// Whether the page thumbnails are shown in two columns, as facing pages: the person's choice
/// ([`set_two_columns`]), or until they choose, whether the document has mirror margins.
pub(crate) fn two_columns(app: &WordApp, ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.get_persisted::<bool>(egui::Id::new(TWO_COLUMNS))).unwrap_or(app.session.doc.settings.mirror_margins)
}

/// Remembers the person's choice of one or two thumbnail columns.
pub(crate) fn set_two_columns(ctx: &egui::Context, two: bool) {
    ctx.data_mut(|d| d.insert_persisted(egui::Id::new(TWO_COLUMNS), two));
}

/// The Pages tab's choice between single pages, in reading order, and facing pages.
fn pages_columns_toggle(app: &WordApp, ui: &mut Ui) {
    use krub_icons::kit::{Slot, strip};
    let two = two_columns(app, ui.ctx());
    let slots = [Slot::text(tl!("Single pages"), !two), Slot::text(tl!("Facing pages"), two)];
    if let Some(i) = strip(ui, egui::Id::new("nav_pages_strip"), ui.available_width(), &slots) {
        set_two_columns(ui.ctx(), i == 1);
    }
    ui.add_space(2.0);
}

/// The narrowest thumbnail that still goes two in a row, points.
const TWO_UP: f32 = 90.0;

/// The rows of `n` single pages two in a row, by page index, in reading order.
fn reading_rows(n: usize) -> Vec<[Option<usize>; 2]> {
    (0..n).step_by(2).map(|i| [Some(i), (i + 1 < n).then_some(i + 1)]).collect()
}

/// The rows of a spread view of `n` pages, by page index, left then right: the first page alone
/// on the right, then the pages in pairs.
fn spread_rows(n: usize) -> Vec<[Option<usize>; 2]> {
    let mut rows = Vec::new();
    if n > 0 {
        rows.push([None, Some(0)]);
    }
    let mut i = 1;
    while i < n {
        rows.push([Some(i), (i + 1 < n).then_some(i + 1)]);
        i += 2;
    }
    rows
}

/// One page's thumbnail, `width` points wide, with its `number` below: centred as "Page 3" in
/// one column, or the bare number at the page's outer `corner` (left or right) in a spread.
/// `None` for a page with no size.
#[allow(clippy::too_many_arguments)]
fn thumbnail(
    app: &WordApp,
    ui: &mut Ui,
    (i, page): (usize, &wordcraft_layout::Page),
    width: f32,
    number: &str,
    corner: Option<egui::Align>,
    cache: &mut ThumbCache,
    budget: &mut usize,
) -> Option<egui::Response> {
    use std::hash::{Hash, Hasher};
    if page.w <= 0.0 || page.h <= 0.0 {
        return None;
    }
    let c = krub_icons::kit::Colors::of(ui);
    let ppp = ui.ctx().pixels_per_point();
    let size = vec2(width, width * page.h / page.w);
    let current = app.session.page_hint == i;
    ui.add_space(6.0);
    let (r, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(r) {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (crate::canvas::page_content_key(page), width.to_bits(), ppp.to_bits()).hash(&mut h);
        let key = h.finish();
        let fresh = cache.get(&i).is_some_and(|(k, _)| *k == key);
        if !fresh && *budget > 0 {
            *budget -= 1;
            let img = wordcraft_render::render_page(&app.session.doc, page, width / page.w * ppp, &crate::canvas::screen_render_options());
            let tex = ui.ctx().load_texture(
                format!("nav page {i}"),
                egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels),
                egui::TextureOptions::LINEAR,
            );
            cache.insert(i, (key, tex));
        } else if !fresh {
            ui.ctx().request_repaint();
        }
        ui.painter().rect_filled(r, 0.0, egui::Color32::WHITE); // pane_guard: paper
        // A stale picture stays until its new one is ready, rather than a blank page.
        if let Some((_, tex)) = cache.get(&i) {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(tex.id(), r, uv, egui::Color32::WHITE); // pane_guard: the page as it is
        }
        if crate::rotate_page::marks(app, i) {
            ui.painter().rect_filled(r, 0.0, crate::theme::PAGE_MARK); // pane_guard: a mark on the paper
        }
        krub_icons::parts::thumb_frame(ui, r, current, resp.hovered());
    }
    let label = crate::i18n::fmt(tl!("Page {page}"), &[("page", number)]);
    ui.add_space(if current { 5.0 } else { 3.0 });
    let font = if current { semibold(11.5) } else { regular(11.5) };
    let shown = if corner.is_some() { number } else { label.as_str() };
    ui.add(egui::Label::new(egui::RichText::new(shown).font(font).color(if current { c.text } else { c.muted })).truncate());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, current, &label));
    Some(resp)
}

/// Constrain each heading to the available pane width so long document text cannot
/// enlarge the panel. The full heading stays accessible on hover.
/// `fold` is `Some(collapsed)` for a heading with subheadings: a triangle before it folds them
/// (Word's navigation pane). Returns the heading's response and whether the triangle was clicked.
fn nav_heading(ui: &mut Ui, level: u8, text: &str, selected: bool, fold: Option<bool>) -> (egui::Response, bool) {
    let fold = fold.map(|folded| (!folded, if folded { tl!("Expand") } else { tl!("Collapse") }));
    let row = krub_icons::parts::ListRow::new(text).level(level.into()).strong(level == 0).on(selected).fold(fold).show(ui);
    (row.response, row.folded)
}

/// Items collected by Copy and Cut, newest first; clicking one pastes it at the caret.
fn clipboard(app: &mut WordApp, ui: &mut Ui) {
    if header(ui, "Clipboard") {
        let _ = app.run("edit.clipboardPane", json!({"value": false}));
        return;
    }
    use krub_icons::kit::{self, Pic, Pill};
    let kind = |i: &wordcraft_engine::cmd::edit::ClipItem| {
        if i.fragment.blocks.iter().any(|b| matches!(b, wordcraft_doc::Block::Table(_))) {
            "table"
        } else if i.text.contains(wordcraft_doc::para::OBJ) {
            "picture"
        } else {
            "fontcolor"
        }
    };
    let items: Vec<(String, &str)> = app.session.clip_history.items().iter().map(|i| (i.preview(), kind(i))).collect();
    let half = kit::col_w(ui, 2);
    kit::grid(ui, |ui| {
        let pill = |ui: &mut Ui, name: &str, icon: &str| {
            ui.add_enabled(!items.is_empty(), |ui: &mut Ui| Pill::new(tl!(name)).icon(icon).width(half).show(ui)).clicked()
        };
        if pill(ui, "Paste All", "paste") {
            let _ = app.run("edit.pasteAllClipboard", json!({}));
            app.canvas.want_focus = true;
        }
        if pill(ui, "Clear All", "delete") {
            let _ = app.run("edit.clearClipboard", json!({}));
        }
    });
    ui.add_space(4.0);
    kit::caption(ui, tl!(if items.is_empty() { "Nothing collected yet. Items you copy or cut appear here." } else { "Click an item to paste it." }));
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt("clipboard_items").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        for (i, (preview, icon)) in items.iter().enumerate() {
            let text = if preview.is_empty() { tl!("(picture or object)") } else { preview.as_str() };
            let mut remove = false;
            let card = krub_icons::parts::card(ui, ("clip", i), false, None, |ui| {
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                    let c = kit::Colors::of(ui);
                    Pic::Named(icon).paint(ui, r, c.icon);
                    let format = egui::TextFormat { font_id: regular(12.0), color: c.text, ..Default::default() };
                    let mut job = egui::text::LayoutJob::single_section(text.to_string(), format);
                    job.wrap.max_width = (ui.available_width() - 28.0).max(40.0);
                    job.wrap.max_rows = 3;
                    ui.add(egui::Label::new(job).selectable(false));
                });
                let at = egui::pos2(ui.max_rect().right() - 10.0, ui.min_rect().top() + 9.0);
                remove = krub_icons::parts::close_button(ui, at, tl!("Delete")).clicked();
            });
            card.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
            if remove {
                let _ = app.run("edit.deleteClipboardItem", json!({"index": i}));
            } else if card.on_hover_text(tl!("Paste")).clicked() {
                let _ = app.run("edit.pasteClipboardItem", json!({"index": i}));
                app.canvas.want_focus = true;
            }
        }
    });
}

/// The Styles page: the commands as a strip of icons, then every style in a row, its name drawn in the
/// style itself (side panels round 4).
fn styles(app: &mut WordApp, ui: &mut Ui) {
    use krub_icons::kit::{Pic, Slot};
    if header(ui, "Styles") {
        let _ = app.run("view.stylesPane", json!({"value": false}));
        return;
    }
    let st = app.session.run("format.state", &json!({})).unwrap_or_default();
    let cur = st.get("style").and_then(Value::as_str).unwrap_or("Normal").to_string();
    let hierarchy_id = egui::Id::new("styles_hierarchical");
    let mut hierarchical = ui.data(|d| d.get_temp::<bool>(hierarchy_id)).unwrap_or(false);
    let slots = [
        ("styles", "New Style…", false),
        ("update", "Update to Match", false),
        ("clear", "Clear", false),
        ("options", "Manage Styles…", false),
        ("find", "Style Inspector", app.session.view.style_inspector),
        ("outline", "Hierarchical", hierarchical),
    ]
    .map(|(icon, name, on)| Slot::icon(Pic::Named(icon), tl!(name), on));
    match krub_icons::kit::strip(ui, egui::Id::new("styles_strip"), ui.available_width(), &slots) {
        Some(0) => app.dialog = crate::dialogs::Dialog::open("newStyle", app),
        Some(1) => {
            let _ = app.run("styles.updateToMatch", json!({}));
        }
        Some(2) => {
            let _ = app.run("format.clear", json!({}));
        }
        Some(3) => {
            let _ = app.run("styles.manage", json!({}));
        }
        Some(4) => {
            let _ = app.run("styles.inspector", json!({}));
        }
        Some(_) => {
            hierarchical = !hierarchical;
            ui.data_mut(|d| d.insert_temp(hierarchy_id, hierarchical));
        }
        None => {}
    }
    ui.add_space(6.0);
    let mut list: Vec<(String, String, bool, Option<String>)> = app
        .session
        .doc
        .styles
        .styles
        .iter()
        .filter(|s| !s.hidden && s.kind != wordcraft_doc::StyleKind::Table)
        .map(|s| (s.id.clone(), crate::i18n::style_name(s), s.kind == wordcraft_doc::StyleKind::Character, s.based_on.clone()))
        .collect();
    list.sort_by_key(|s| s.1.to_lowercase());
    let list = if hierarchical { style_hierarchy(list) } else { list.into_iter().map(|s| (s, 0)).collect() };
    // The list follows the caret to another style, if that one is out of sight.
    let seen = egui::Id::new("styles_pane_current");
    let moved = ui.data(|d| d.get_temp::<String>(seen)).is_some_and(|was| was != cur);
    ui.data_mut(|d| d.insert_temp(seen, cur.clone()));
    egui::ScrollArea::vertical().id_salt("styles_list").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for ((id, name, is_char, _), depth) in list {
            let on = id == cur;
            let hidden = egui::text::LayoutJob::single_section(name.clone(), egui::TextFormat::simple(regular(12.0), egui::Color32::TRANSPARENT));
            let row = krub_icons::parts::ListRow::new(&name).job(hidden).right(if is_char { "a" } else { "¶" }).level(depth).on(on).show(ui);
            crate::previews::style_name_in(app, ui, row.text, &id, &name, is_char);
            let r = row.response;
            if on && moved && !ui.clip_rect().contains_rect(r.rect) {
                ui.scroll_to_rect_animation(r.rect, Some(egui::Align::Center), egui::style::ScrollAnimation::none());
            }
            if r.clicked() {
                let _ = app.run("para.style", json!({"style": id}));
                app.canvas.want_focus = true;
            }
            r.context_menu(|ui| {
                if menu_line(ui, "pencil", tl!("Modify…")) {
                    app.dialog = crate::dialogs::Dialog::modify_style(app, &id);
                    ui.close();
                }
                if menu_line(ui, "update", tl!("Update to Match Selection")) {
                    let _ = app.run("styles.updateToMatch", json!({"style": id}));
                    ui.close();
                }
                if menu_line(ui, "delete", tl!("Delete")) {
                    let _ = app.run("styles.delete", json!({"style": id}));
                    ui.close();
                }
            });
        }
    });
}

/// Order styles by their actual inheritance, tolerating missing parents and malformed cycles.
fn style_hierarchy(list: Vec<(String, String, bool, Option<String>)>) -> Vec<((String, String, bool, Option<String>), usize)> {
    let mut result = Vec::new();
    let mut visited = std::collections::HashSet::new();
    fn visit(
        index: usize,
        depth: usize,
        list: &[(String, String, bool, Option<String>)],
        visited: &mut std::collections::HashSet<usize>,
        out: &mut Vec<((String, String, bool, Option<String>), usize)>,
    ) {
        if !visited.insert(index) {
            return;
        }
        let Some(style) = list.get(index) else { return };
        out.push((style.clone(), depth));
        for (child, item) in list.iter().enumerate() {
            if item.3.as_deref() == Some(style.0.as_str()) && item.2 == style.2 {
                visit(child, depth.saturating_add(1).min(20), list, visited, out);
            }
        }
    }
    for (i, item) in list.iter().enumerate() {
        if !list.iter().any(|parent| Some(parent.0.as_str()) == item.3.as_deref() && parent.2 == item.2) {
            visit(i, 0, &list, &mut visited, &mut result);
        }
    }
    for i in 0..list.len() {
        visit(i, 0, &list, &mut visited, &mut result);
    }
    result
}

#[cfg(test)]
#[test]
fn hierarchy_orders_children_and_survives_invalid_cycles() {
    let style = |id: &str, parent: Option<&str>| (id.to_string(), id.to_string(), false, parent.map(str::to_string));
    let list = vec![style("child", Some("root")), style("root", None), style("loop-a", Some("loop-b")), style("loop-b", Some("loop-a"))];
    let ordered = style_hierarchy(list);
    assert_eq!(ordered.len(), 4);
    assert_eq!(ordered[0].0.0, "root");
    assert_eq!(ordered[1].0.0, "child");
    assert_eq!(ordered[1].1, 1);
}

/// The Comments pane: the list the three KrubOffice apps share (`krub_icons::comment_pane`; owner,
/// 2026-12-22). The selected card is the one last clicked, or the one the caret came to.
fn comments(app: &mut WordApp, ui: &mut Ui) {
    use krub_icons::comment_pane::{self, Action, Card, Pane, Reply};
    if header(ui, "Comments") {
        let _ = app.run("view.commentsPane", json!({"value": false}));
        return;
    }
    let list = wordcraft_engine::cmd::review::comment_list(&app.session);
    let layout = app.session.layout();
    let page = |pos: &Pos| layout.page_of(pos).and_then(|i| layout.pages.get(i)).map(|p| p.number);
    let doc = &app.session.doc;
    let text = |part: u32| doc.plain_text(StoryRef::Part(part));
    let mut cards: Vec<Card> = Vec::new();
    let mut anchors: Vec<(u64, Pos)> = Vec::new();
    // The threads first, then the replies: a reply goes under its thread, and one whose thread is gone
    // stands by itself.
    let is_reply = |id: &u32| doc.comments.get(id).and_then(|c| c.parent).is_some_and(|p| doc.comments.contains_key(&p));
    let (replies, roots): (Vec<_>, Vec<_>) = list.iter().partition(|(id, _)| is_reply(id));
    let mut under: std::collections::HashMap<u32, u64> = roots.iter().map(|(id, _)| (*id, u64::from(*id))).collect();
    for (id, pos) in roots.into_iter().chain(replies) {
        let Some(c) = doc.comments.get(id) else { continue };
        let key = u64::from(*id);
        let owner = c.parent.and_then(|p| under.get(&p).copied());
        if let Some(root) = owner.and_then(|o| cards.iter_mut().find(|k| k.key == o)) {
            under.insert(*id, root.key);
            root.replies.push(Reply { key: Some(key), author: c.author.clone(), when: comment_pane::stamp(&c.date), text: text(c.part) });
            continue;
        }
        if let Some(pos) = pos {
            anchors.push((key, pos.clone()));
        }
        cards.push(Card {
            key,
            author: c.author.clone(),
            initials: c.initials.clone(),
            when: comment_pane::stamp(&c.date),
            badge: pos.as_ref().and_then(page).map(|n| crate::i18n::fmt(tl!("Page {n}"), &[("n", &n.to_string())])).unwrap_or_default(),
            text: text(c.part),
            resolved: c.resolved,
            editable: true,
            ..Card::default()
        });
    }
    let (picked, seen) = (egui::Id::new("comment_pane_selected"), egui::Id::new("comment_pane_caret"));
    let mut selected = ui.data(|d| d.get_temp::<u64>(picked));
    let caret = app.session.sel.focus.clone();
    if ui.data(|d| d.get_temp::<Pos>(seen)).as_ref() != Some(&caret) {
        if let Some((k, _)) = anchors.iter().find(|(_, p)| *p == caret).filter(|_| !anchors.iter().any(|(k, p)| Some(*k) == selected && *p == caret))
        {
            selected = Some(*k);
        }
        ui.data_mut(|d| d.insert_temp(seen, caret));
    }
    // New Comment opens its card ready to type.
    if let Some(id) = app.comment_focus.take() {
        let key = u64::from(id);
        selected = Some(key);
        let now = doc.comments.get(&id).map(|c| text(c.part)).unwrap_or_default();
        comment_pane::start_edit(ui.ctx(), key, &now);
    }
    let selected = selected.filter(|k| cards.iter().any(|c| c.key == *k));
    ui.data_mut(|d| match selected {
        Some(k) => {
            d.insert_temp(picked, k);
        }
        None => d.remove::<u64>(picked),
    });
    egui::ScrollArea::vertical().show(ui, |ui| {
        let pane = Pane { cards: &cards, selected, draft: None };
        for action in comment_pane::show(ui, &pane, &|s| tl!(s).to_string()) {
            let _ = match action {
                Action::New => app.run("review.newComment", json!({"text": ""})),
                Action::Drafted(_) => continue,
                Action::Select(k) => {
                    ui.data_mut(|d| d.insert_temp(picked, k));
                    let Some((_, pos)) = anchors.iter().find(|(id, _)| *id == k) else { continue };
                    app.run("caret.set", json!({"pos": pos}))
                }
                Action::Edit(k, text) => app.run("review.editComment", json!({"id": k, "text": text})),
                Action::Reply(k, text) => app.run("review.reply", json!({"id": k, "text": text})),
                Action::Resolve(k, on) => app.run("review.resolveComment", json!({"id": k, "value": on})),
                Action::Delete(k) => app.run("review.deleteComment", json!({"id": k})),
            };
        }
    });
}

fn edit_key(id: u32) -> egui::Id {
    egui::Id::new(("comment_edit", id))
}

fn reply_key(id: u32) -> egui::Id {
    egui::Id::new(("comment_reply", id))
}

/// A comment's text, editable in place (the Comments pane and the balloons). Typing stays in a
/// draft until the field loses focus; then [`commit_comment`] writes it back with one
/// `review.editComment`, so each editing session is one undo step.
pub(crate) fn comment_editor(app: &mut WordApp, ui: &mut Ui, id: u32, font: Option<egui::FontId>, focus: bool) {
    let Some(part) = app.session.doc.comments.get(&id).map(|c| c.part) else { return };
    let key = edit_key(id);
    let mut text = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| app.session.doc.plain_text(StoryRef::Part(part)));
    let hint = tl!("Add a comment");
    let r = krub_icons::kit::text_area_in(ui, key.with("box"), [hint, hint], &mut text, 1, font.unwrap_or(regular(12.5)));
    if focus {
        r.request_focus();
    }
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(key, text));
    }
    if r.lost_focus() {
        commit_comment(app, ui.ctx(), id);
    }
}

/// Write a comment's draft text back, when it has one that differs from the comment.
pub(crate) fn commit_comment(app: &mut WordApp, ctx: &egui::Context, id: u32) {
    // Typed in a balloon, or in the pane's card.
    let typed = ctx.data_mut(|d| d.remove_temp::<String>(edit_key(id))).or_else(|| {
        let (_, text) = krub_icons::comment_pane::editing(ctx).filter(|(k, _)| *k == u64::from(id))?;
        krub_icons::comment_pane::stop_edit(ctx);
        Some(text)
    });
    let Some(text) = typed else { return };
    let Some(part) = app.session.doc.comments.get(&id).map(|c| c.part) else { return };
    if text != app.session.doc.plain_text(StoryRef::Part(part)) {
        let _ = app.run("review.editComment", json!({"id": id, "text": text}));
    }
}

/// The comment a reply to `id` answers: replies to a reply join its thread.
fn thread_root(app: &WordApp, id: u32) -> u32 {
    match app.session.doc.comments.get(&id).and_then(|c| c.parent) {
        Some(p) if app.session.doc.comments.contains_key(&p) => p,
        _ => id,
    }
}

/// A field for replying to a comment. When it loses focus a non-empty reply is posted with
/// `review.reply`; returns true when the field is done (posted or left empty).
pub(crate) fn reply_editor(app: &mut WordApp, ui: &mut Ui, id: u32, font: Option<egui::FontId>, focus: bool) -> bool {
    let key = reply_key(id);
    let mut text = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
    let hint = tl!("Write a reply");
    let r = krub_icons::kit::text_area_in(ui, key.with("box"), [hint, hint], &mut text, 1, font.unwrap_or(regular(12.5)));
    if focus {
        r.request_focus();
    }
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(key, text));
    }
    if r.lost_focus() {
        commit_reply(app, ui.ctx(), id);
        return true;
    }
    false
}

/// Post a pending reply draft to comment `id` (nothing when there is none or it is blank).
pub(crate) fn commit_reply(app: &mut WordApp, ctx: &egui::Context, id: u32) {
    let Some(text) = ctx.data_mut(|d| d.remove_temp::<String>(reply_key(id))) else { return };
    if !text.trim().is_empty() {
        let root = thread_root(app, id);
        let _ = app.run("review.reply", json!({"id": root, "text": text.trim_end()}));
    }
}

/// Style Inspector: the paragraph and character levels at the caret, each with its style and the
/// direct formatting on top, and a button to clear each level.
fn inspector(app: &mut WordApp, ui: &mut Ui) {
    if header(ui, "Style Inspector") {
        let _ = app.run("styles.inspector", json!({"value": false}));
        return;
    }
    // Read-only, so call it directly: running the command every frame would pay for the command
    // machinery and consume per-command state (a pending `join_next_undo`) just to draw the pane.
    let r = wordcraft_engine::cmd::inspector::inspect(&app.session);
    let none = tl!("None").to_string();
    let para = &r["paragraph"];
    let chr = &r["character"];
    let pstyle = para["styleName"].as_str().unwrap_or("Normal").to_string();
    let cstyle = chr["styleName"].as_str().map(str::to_string);
    // Built-in style names show in the interface language; the document keeps the English ones.
    let shown = |id: &Value, name: &str| {
        id.as_str().and_then(|id| app.session.doc.styles.get(id)).map(crate::i18n::style_name).unwrap_or_else(|| name.to_string())
    };
    let pstyle_shown = shown(&para["style"], &pstyle);
    let cstyle_shown = cstyle.as_deref().map(|n| shown(&chr["style"], n));
    let pdirect = direct_list(&para["direct"]);
    let cdirect = direct_list(&chr["direct"]);
    let mut clear: Option<&str> = None;
    use krub_icons::{kit::Pill, parts::value_row};
    let shown_or = |s: String| if s.is_empty() { none.clone() } else { s };
    // A level's two rows: its style, and what is set on top of it; each can be cleared where it is set.
    let level = |ui: &mut Ui, title: &str, [style, direct]: [(String, &str, Option<&'static str>); 2], out: &mut Option<&'static str>| {
        krub_icons::pane_ui::section(ui, egui::Id::new(("inspector_section", title)), tl!(title), true, |ui| {
            for (label, (value, tip, id)) in [("Style", style), ("Direct formatting", direct)] {
                if value_row(ui, tl!(label), &value, id.map(|_| tl!(tip))) {
                    *out = id;
                }
            }
        });
    };
    egui::ScrollArea::vertical().id_salt("inspector_list").auto_shrink([false, false]).show(ui, |ui| {
        let normal = pstyle == "Normal" && para["style"] == "Normal";
        let direct = |list: &[String], id: &'static str| (shown_or(list.join(", ")), (!list.is_empty()).then_some(id));
        let (ptext, pclear) = direct(&pdirect, "paragraphFormatting");
        let (ctext, cclear) = direct(&cdirect, "characterFormatting");
        level(
            ui,
            "Paragraph",
            [(pstyle_shown.clone(), "Reset to Normal", (!normal).then_some("paragraphStyle")), (ptext, "Clear Paragraph Formatting", pclear)],
            &mut clear,
        );
        let cid = cstyle_shown.is_some().then_some("characterStyle");
        level(
            ui,
            "Characters",
            [(cstyle_shown.clone().unwrap_or_else(|| none.clone()), "Clear Character Style", cid), (ctext, "Clear Character Formatting", cclear)],
            &mut clear,
        );
        ui.add_space(8.0);
        if Pill::new(tl!("Clear All")).name(tl!("Clear All Formatting")).centred().show(ui).on_hover_text(tl!("Clear All Formatting")).clicked() {
            let _ = app.run("format.clear", json!({}));
            app.canvas.want_focus = true;
        }
        ui.add_space(2.0);
        if Pill::new(tl!("Open the Styles page")).centred().show(ui).clicked() {
            let _ = app.run("view.stylesPane", json!({"value": true}));
        }
    });
    if let Some(level) = clear {
        let _ = app.run("styles.inspectorClear", json!({"level": level}));
        app.canvas.want_focus = true;
    }
}

/// Readable descriptions of the inspector's `direct` entries (`[{"prop", "value"}]`).
fn direct_list(v: &Value) -> Vec<String> {
    v.as_array().map(|a| describe_props(a)).unwrap_or_default()
}

/// Each `{"prop", "value"}` of a list (the Style Inspector's, or a formatting change's) as text.
pub(crate) fn describe_props(list: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for d in list.iter().take(64) {
        // Bold is one thing to a reader, though a file keeps it for Latin and for Thai text apart.
        let prop = d["prop"].as_str().unwrap_or("");
        let text = describe(prop.strip_suffix("Cs").unwrap_or(prop), &d["value"]);
        if !out.contains(&text) {
            out.push(text);
        }
    }
    out
}

/// "Bold", "Not Italic", "Font: Arial", "Size: 14 pt"…
fn describe(prop: &str, v: &Value) -> String {
    let label = match prop {
        "font" => "Font",
        "size" => "Size",
        "bold" => "Bold",
        "italic" => "Italic",
        "underline" => "Underline",
        "underlineColor" => "Underline color",
        "strike" => "Strikethrough",
        "doubleStrike" => "Double strikethrough",
        "color" => "Font color",
        "highlight" => "Highlight",
        "shading" => "Shading",
        "vertAlign" => "Position",
        "caps" => "All caps",
        "smallCaps" => "Small caps",
        "hidden" => "Hidden",
        "spacing" => "Character spacing",
        "scale" => "Scale",
        "position" => "Raised/lowered",
        "outline" => "Outline",
        "shadow" => "Shadow",
        "emboss" => "Emboss",
        "engrave" => "Engrave",
        "align" => "Alignment",
        "indentLeft" => "Left indent",
        "indentRight" => "Right indent",
        "indentFirst" => "First line",
        "spaceBefore" => "Space before",
        "spaceAfter" => "Space after",
        "lineSpacing" => "Line spacing",
        "contextualSpacing" => "Don't add space between paragraphs of the same style",
        "mirrorIndents" => "Mirror indents",
        "keepNext" => "Keep with next",
        "keepLines" => "Keep lines together",
        "pageBreakBefore" => "Page break before",
        "widowControl" => "Widow/Orphan control",
        "outlineLevel" => "Outline level",
        "tabs" => "Tabs",
        "borders" => "Borders",
        "suppressHyphens" => "Don't hyphenate",
        "suppressLineNumbers" => "Suppress line numbers",
        "bidi" => "Right-to-left",
        "dropCap" => "Drop cap",
        "style" => "Style",
        "numbering" => "Numbering",
        "lang" => "Language",
        other => other,
    };
    let label = tl!(label);
    let pt = |x: f64| crate::i18n::fmt(tl!("{n} pt"), &[("n", &trim_num(x))]);
    let hex = |c: &Value| -> Option<String> {
        let a = c.as_array()?;
        let ch = |i: usize| a.get(i).and_then(Value::as_u64).unwrap_or(0).min(255);
        Some(format!("#{:02X}{:02X}{:02X}", ch(0), ch(1), ch(2)))
    };
    let value = match (prop, v) {
        (_, Value::Bool(true)) => return label.to_string(),
        (_, Value::Bool(false)) => return crate::i18n::fmt(tl!("Not {name}"), &[("name", label)]),
        ("scale", Value::Number(n)) => format!("{}%", trim_num(n.as_f64().unwrap_or(100.0))),
        ("outlineLevel", Value::Number(n)) => match n.as_u64().unwrap_or(9) {
            l @ 0..=8 => crate::i18n::fmt(tl!("Level {n}"), &[("n", &(l + 1).to_string())]),
            _ => tl!("Body Text").to_string(),
        },
        ("dropCap", Value::Number(n)) => crate::i18n::fmt(tl!("{n} lines"), &[("n", &n.to_string())]),
        (_, Value::Number(n)) => pt(n.as_f64().unwrap_or(0.0)),
        ("align", Value::String(s)) => tl!(match s.as_str() {
            "center" => "Centered",
            "right" => "Right",
            "justify" => "Justified",
            "distribute" => "Distributed",
            "thaiDistribute" => "Thai Distribution",
            _ => "Left",
        })
        .to_string(),
        ("color", Value::String(_)) => tl!("Automatic").to_string(),
        ("color", Value::Object(o)) => o.get("Rgb").and_then(hex).unwrap_or_default(),
        (_, Value::Array(_)) if prop != "tabs" => hex(v).unwrap_or_default(),
        ("lineSpacing", Value::Object(o)) => {
            let x = o.get("value").and_then(Value::as_f64).unwrap_or(1.0);
            match o.get("rule").and_then(Value::as_str) {
                Some("atLeast") => crate::i18n::fmt(tl!("At least {n}"), &[("n", &pt(x))]),
                Some("exactly") => crate::i18n::fmt(tl!("Exactly {n}"), &[("n", &pt(x))]),
                _ => crate::i18n::fmt(tl!("{n} lines"), &[("n", &trim_num(x))]),
            }
        }
        (_, Value::String(s)) => tl!(&camel_words(s)).to_string(),
        _ => return label.to_string(),
    };
    format!("{label}: {value}")
}

/// `1.50` → `1.5`, `12.0` → `12`.
fn trim_num(x: f64) -> String {
    let s = format!("{:.2}", if x.is_finite() { x } else { 0.0 });
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `dotDash` → `Dot dash` (enum values from the document model).
fn camel_words(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for (i, c) in s.chars().take(64).enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use krub_icons::comment_pane::stamp as comment_stamp;

    #[test]
    fn style_controls_wrap_and_hierarchy_and_inspector_toggle() {
        use egui::accesskit::Role;
        use egui_kittest::kittest::Queryable;
        let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        app.session.view.styles_pane = true;
        let hierarchy = std::rc::Rc::new(std::cell::Cell::new(false));
        let observed = hierarchy.clone();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            move |ui, app: &mut crate::WordApp| {
                app.logic(ui.ctx());
                app.ui(ui);
                observed.set(ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("styles_hierarchical"))).unwrap_or(false));
            },
            app,
        );
        h.run_steps(4);
        for label in ["New Style…", "Update to Match", "Clear", "Manage Styles…", "Style Inspector", "Hierarchical"] {
            assert!(h.get_by_label(label).rect().max.x <= 1440.0, "{label} escapes the pane");
        }
        // One even row of five (owner, 2026-11-22).
        let row: Vec<egui::Rect> =
            ["New Style…", "Update to Match", "Clear", "Manage Styles…", "Style Inspector"].iter().map(|l| h.get_by_label(l).rect()).collect();
        for r in &row {
            assert!((r.width() - row[0].width()).abs() < 0.5 && (r.top() - row[0].top()).abs() < 0.5, "the actions are one even row");
        }
        h.get_by_role_and_label(Role::Button, "Hierarchical").click();
        h.run_steps(3);
        assert!(hierarchy.get());
        h.get_by_role_and_label(Role::Button, "Hierarchical").click();
        h.run_steps(3);
        assert!(!hierarchy.get());
        h.get_by_role_and_label(Role::Button, "Style Inspector").click();
        h.run_steps(3);
        assert!(h.state().session.view.style_inspector);
    }

    #[test]
    fn browser_mac_control_click_on_a_style_opens_modify() {
        use egui_kittest::kittest::Queryable;
        let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        app.session.view.styles_pane = true;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        let at = h.query_all_by_label("Heading 1").map(|n| n.rect().center()).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
        h.event(egui::Event::PointerMoved(at));
        h.step();
        for pressed in [true, false] {
            let mut raw = egui::RawInput {
                events: vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::CTRL }],
                ..Default::default()
            };
            h.state_mut().raw_input_hook_for_os(&mut raw, egui::os::OperatingSystem::Mac);
            for event in raw.events {
                h.event(event);
            }
            h.step();
        }
        h.run_steps(2);
        h.get_by_label("Update to Match Selection");
        h.get_by_label("Modify…").click();
        h.run_steps(2);
        assert!(matches!(h.state().dialog, Some(crate::dialogs::Dialog::ModifyStyle { .. })));
    }

    /// The style's right-click menu is as wide as its longest line, near the pointer and inside the
    /// window (owner, 2026-12-25: it was 600 points wide).
    #[test]
    fn the_style_menu_is_as_wide_as_its_text() {
        use egui_kittest::kittest::Queryable;
        for (lang, lines) in [("en", ["Modify…", "Update to Match Selection", "Delete"]), ("th", ["ปรับเปลี่ยน…", "อัปเดตให้ตรงกับส่วนที่เลือก", "ลบ"])]
        {
            let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
            app.run("ui.language", serde_json::json!({"value": lang})).unwrap();
            app.session.view.styles_pane = true;
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
                |ui, app: &mut crate::WordApp| {
                    app.logic(ui.ctx());
                    app.ui(ui);
                },
                app,
            );
            h.run_steps(4);
            // A row of the list in sight (each language sorts them its own way).
            let names: Vec<String> = h.state().session.doc.styles.styles.iter().map(crate::i18n::style_name).collect();
            let seen = |r: &egui::Rect| r.min.x > 1000.0 && r.min.y > 250.0 && r.max.y < 700.0;
            let row = names.iter().flat_map(|n| h.query_all_by_label(n)).map(|n| n.rect()).find(seen).unwrap();
            let at = row.center();
            h.event(egui::Event::PointerMoved(at));
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() });
                h.step();
            }
            h.run_steps(3);
            let rects = lines.map(|l| h.get_all_by_label(l).map(|n| n.rect()).max_by(|a, b| a.width().total_cmp(&b.width())).unwrap());
            let font = egui::FontId::proportional(12.0);
            let longest = lines
                .iter()
                .map(|l| h.ctx.fonts_mut(|f| f.layout_no_wrap((*l).to_string(), font.clone(), egui::Color32::BLACK).size().x))
                .fold(0.0, f32::max);
            for r in rects {
                // Its icon's place, the text and the room at the end.
                assert!((r.width() - (longest + 44.0).max(120.0)).abs() < 2.0, "{lang}: {r:?} for text of {longest}");
                assert!(r.min.x >= 0.0 && r.max.x <= 1440.0 && r.max.y <= 900.0, "{lang}: {r:?} leaves the window");
            }
            assert!((rects[0].min.x - at.x).abs() < 200.0 && (rects[0].min.y - at.y).abs() < 60.0, "{lang}: {rects:?} is far from {at}");
        }
    }

    /// The Comments pane nests replies, goes to a clicked comment and works on the selected one; an
    /// edit left for another card is saved.
    #[test]
    fn the_comments_pane_works_on_the_selected_thread() {
        use egui_kittest::kittest::Queryable;
        use serde_json::json;
        let mut a = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        a.run("text.insert", json!({"text": "alpha beta"})).unwrap();
        let mut ids = Vec::new();
        for word in ["alpha", "beta"] {
            a.run("select.text", json!({"text": word})).unwrap();
            ids.push(a.session.run("review.newComment", &json!({"text": format!("on {word}")})).unwrap()["id"].as_u64().unwrap());
        }
        let reply = a.session.run("review.reply", &json!({"id": ids[0], "text": "an answer"})).unwrap()["id"].as_u64().unwrap() as u32;
        a.run("view.commentsPane", json!({"value": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 1000.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        let press = |h: &mut egui_kittest::Harness<crate::WordApp>, label: &str| {
            h.get_all_by_label(label).max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
            h.run_steps(3);
        };
        let text = |h: &egui_kittest::Harness<crate::WordApp>, id: u32| {
            let doc = &h.state().session.doc;
            doc.comments.get(&id).map(|c| doc.plain_text(wordcraft_doc::StoryRef::Part(c.part)))
        };
        h.get_by_label_contains(": on alpha").click();
        h.run_steps(3);
        press(&mut h, "Edit");
        h.event(egui::Event::Text("!".into()));
        h.run_steps(2);
        // Going to the other card keeps what was typed.
        h.get_by_label_contains(": on beta").click();
        h.run_steps(4);
        assert!(text(&h, ids[0] as u32).is_some_and(|t| t.contains('!')), "{:?}", text(&h, ids[0] as u32));
        press(&mut h, "Mark as resolved");
        assert!(h.state().session.doc.comments[&(ids[1] as u32)].resolved);
        assert!(!h.state().session.doc.comments[&(ids[0] as u32)].resolved);
        press(&mut h, "Delete");
        assert_eq!(text(&h, ids[1] as u32), None);
        // A reply is deleted by itself.
        let first = h.get_all_by_label_contains("on alpha").max_by(|a, b| a.rect().area().total_cmp(&b.rect().area())).unwrap();
        first.click();
        h.run_steps(3);
        press(&mut h, "Delete: an answer");
        assert_eq!((text(&h, reply), text(&h, ids[0] as u32).is_some()), (None, true));
    }

    #[test]
    fn comment_stamp_keeps_date_and_time() {
        assert_eq!(comment_stamp("2026-10-12T04:44:31Z"), "2026-10-12 04:44");
        assert_eq!(comment_stamp("2026-10-12"), "2026-10-12");
        assert_eq!(comment_stamp(""), "");
    }
}

#[cfg(test)]
mod describe_tests {
    use super::*;

    /// A property kept for Latin and Thai text apart reads once; different values both show.
    #[test]
    fn the_thai_half_of_a_property_reads_as_the_property() {
        let list = [json!({"prop": "bold", "value": true}), json!({"prop": "boldCs", "value": true})];
        assert_eq!(describe_props(&list), describe_props(&list[..1]));
        let sizes = [json!({"prop": "size", "value": 12.0}), json!({"prop": "sizeCs", "value": 16.0})];
        assert_eq!(describe_props(&sizes).len(), 2);
        assert!(describe_props(&sizes).iter().all(|s| !s.contains("Cs")));
    }
}

#[cfg(test)]
mod navigation_tests {
    use super::*;

    #[test]
    fn objects_navigation_jumps_to_table_and_bookmark() {
        use egui_kittest::kittest::Queryable;
        let mut app =
            crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Introduction")), crate::Services::default());
        app.run("insert.bookmark", json!({"name": "Start"})).unwrap();
        app.run("insert.table", json!({"rows": 1, "cols": 1})).unwrap();
        app.run("view.navigationPane", json!({"value": true})).unwrap();
        app.ui.nav_tab = "objects".into();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        h.get_by_label("Table 1").click();
        h.run_steps(3);
        assert!(h.state().session.sel.focus.path.cell().is_some());
        h.get_by_label("Start").click();
        h.run_steps(3);
        assert_eq!(h.state().session.sel.focus.path.depth(), 0);
    }

    #[test]
    fn long_headings_truncate_without_stretching_navigation() {
        let text = "An extremely long heading with words that must stay inside the navigation pane ".repeat(20);
        for (width, level) in [(260.0, 0), (180.0, 5)] {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0));
            let mut panel_rect = egui::Rect::NOTHING;
            let mut heading_rect = egui::Rect::NOTHING;
            let output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                let result = egui::Panel::left("navigation_test")
                    .default_size(width)
                    .resizable(true)
                    .show(ui, |ui| egui::ScrollArea::vertical().show(ui, |ui| nav_heading(ui, level, &text, true, None).0).inner);
                panel_rect = result.response.rect;
                heading_rect = result.inner.rect;
            });

            assert!(panel_rect.width() < width + 20.0, "long heading expanded the {width}px pane to {panel_rect:?}");
            assert!(heading_rect.max.x <= panel_rect.max.x, "heading escaped pane: {heading_rect:?} / {panel_rect:?}");
            assert!(
                output.shapes.iter().any(|s| match &s.shape {
                    egui::Shape::Text(t) => {
                        t.galley.elided && t.galley.rows.last().is_some_and(|r| r.row.glyphs.last().is_some_and(|g| g.chr == '…'))
                    }
                    _ => false,
                }),
                "long heading must render a trailing ellipsis at {width}px"
            );
            output.drop_without_applying_deltas();
        }
    }

    /// Numbered headings show their number in Navigation › Headings, as on the page.
    #[test]
    fn numbered_headings_show_their_number() {
        use egui_kittest::kittest::Queryable;
        let mut a =
            crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Intro\nBody")), crate::Services::default());
        a.run("select.text", json!({"text": "Intro"})).unwrap();
        a.run("list.define", json!({"levels": [{"format": "decimal", "text": "%1.", "style": "Heading1"}]})).unwrap();
        a.run("view.navigationPane", json!({"value": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        // Navigation opens on the page thumbnails (owner, 2026-11-23); its Headings tab lists them.
        h.get_by_label("Headings").click();
        h.run_steps(4);
        assert!(h.query_by_label("1. Intro").is_some(), "the heading is listed with its number");
    }

    /// Headings fold like Word's navigation pane: a heading's triangle hides its subheadings,
    /// and only headings with subheadings get one.
    #[test]
    fn headings_collapse_and_expand() {
        let levels = [0u8, 1, 2, 1, 0, 1];
        let items: Vec<(wordcraft_doc::Path, u8, String)> =
            levels.iter().enumerate().map(|(i, &lv)| (wordcraft_doc::Path::default(), lv, format!("H{i}"))).collect();
        let keys = heading_keys(&items);
        let mut folded = std::collections::HashSet::new();
        assert_eq!(visible_headings(&levels, &keys, &folded), vec![true; 6]);
        folded.insert(keys[1].clone());
        assert_eq!(visible_headings(&levels, &keys, &folded), vec![true, true, false, true, true, true], "only H1's child hides");
        folded.insert(keys[0].clone());
        assert_eq!(visible_headings(&levels, &keys, &folded), vec![true, false, false, false, true, true], "the whole chapter folds");
        // The same text twice keeps separate keys.
        let twice = vec![(wordcraft_doc::Path::default(), 0, "A".to_string()), (wordcraft_doc::Path::default(), 0, "A".to_string())];
        let k = heading_keys(&twice);
        assert_ne!(k[0], k[1]);
    }

    /// Clicking a chapter's triangle in the app hides its subheadings and shows them again.
    #[test]
    fn navigation_triangle_folds_subheadings() {
        use egui_kittest::kittest::Queryable;
        let mut a = crate::WordApp::new(
            wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Chapter\nSection\nBody")),
            crate::Services::default(),
        );
        a.run("select.text", json!({"text": "Chapter"})).unwrap();
        a.run("styles.apply", json!({"style": "Heading 1"})).unwrap();
        a.run("select.text", json!({"text": "Section"})).unwrap();
        a.run("styles.apply", json!({"style": "Heading 2"})).unwrap();
        a.run("view.navigationPane", json!({"value": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        h.get_by_label("Headings").click();
        h.run_steps(4);
        assert!(h.query_by_label("Section").is_some(), "subheading listed");
        h.get_by_label("Collapse").click();
        h.run_steps(4);
        assert!(h.query_by_label("Section").is_none(), "subheading folded away");
        assert!(h.query_by_label("Chapter").is_some(), "chapter stays");
        h.get_by_label("Expand").click();
        h.run_steps(4);
        assert!(h.query_by_label("Section").is_some(), "subheading back");
    }

    /// Word lists headings flush left, each level indented under its parent (#1199).
    #[test]
    fn headings_align_left_and_indent_by_level() {
        let text_left = |level: u8| {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0));
            let mut panel_left = 0.0;
            let output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                let result = egui::Panel::left("navigation_test").default_size(260.0).show(ui, |ui| nav_heading(ui, level, "Kilns", false, None));
                panel_left = result.response.rect.min.x;
            });
            let x = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Kilns" => Some(t.pos.x + t.galley.rect.min.x),
                    _ => None,
                })
                .unwrap();
            output.drop_without_applying_deltas();
            x - panel_left
        };
        let (top, second) = (text_left(0), text_left(1));
        assert!(top < 30.0, "a top-level heading starts at the pane's left edge, not centred: {top}px in");
        assert!((second - top - 14.0).abs() < 0.5, "a level-2 heading is indented 14px under its parent: {top} / {second}");
    }

    /// Thai headings drew as `?`: the interface fonts had no Thai. With a Thai font installed, the
    /// interface families now have glyphs for it.
    #[test]
    fn thai_heading_text_has_glyphs() {
        if wordcraft_fonts::FontDb::global().fallback_for('ก', u32::MAX).is_none() {
            return; // No Thai font on this machine: nothing to fall back to.
        }
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {}).drop_without_applying_deltas();
        for font in [regular(12.5), semibold(12.5), crate::theme::medium(12.5)] {
            assert!(ctx.fonts_mut(|f| f.has_glyphs(&font, "ชื่อเต็มของกรุงเทพมหานคร")), "{font:?} draws Thai");
        }
    }

    /// With mirror margins the thumbnails face each other as printed pages do: page 1 alone on the
    /// right, then 2 beside 3 and 4 beside 5; without them, two in a row in reading order.
    #[test]
    fn mirror_margins_show_the_thumbnails_in_spreads() {
        assert_eq!(spread_rows(0), Vec::<[Option<usize>; 2]>::new());
        assert_eq!(spread_rows(4), vec![[None, Some(0)], [Some(1), Some(2)], [Some(3), None]]);
        assert_eq!(reading_rows(3), vec![[Some(0), Some(1)], [Some(2), None]]);
        let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        for k in 1..=5 {
            if k > 1 {
                a.run("insert.pageBreak", json!({})).unwrap();
            }
            a.run("text.insert", json!({"text": format!("Page {k}")})).unwrap();
        }
        a.run("layout.margins", json!({"preset": "mirrored"})).unwrap();
        a.run("ui.navTab", json!({"tab": "pages"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(8);
        let at = |h: &egui_kittest::Harness<'_, WordApp>, n: u32| {
            egui_kittest::kittest::Queryable::get_by_role_and_label(h, egui::accesskit::Role::Button, &format!("Page {n}")).rect()
        };
        let (p1, p2, p3, p4, p5) = (at(&h, 1), at(&h, 2), at(&h, 3), at(&h, 4), at(&h, 5));
        assert!((p2.min.y - p3.min.y).abs() < 1.0 && (p4.min.y - p5.min.y).abs() < 1.0, "2 faces 3 and 4 faces 5");
        assert!(p2.max.x < p3.min.x && p1.min.x > p2.max.x, "even pages on the left, odd on the right");
        assert!((p1.min.x - p3.min.x).abs() < 1.0 && p1.max.y < p2.min.y, "page 1 alone, on the right");
        h.state_mut().run("layout.margins", json!({"preset": "normal"})).unwrap();
        h.run_steps(4);
        let (p1, p2, p3) = (at(&h, 1), at(&h, 2), at(&h, 3));
        assert!((p1.min.y - p2.min.y).abs() < 1.0 && p1.max.x < p2.min.x, "1 beside 2 again");
        assert!((p1.min.x - p3.min.x).abs() < 1.0 && p1.max.y < p3.min.y, "3 under 1");
    }

    /// The Pages tab's Facing pages button shows any document (no mirror margins here) as a bound
    /// report's spreads, remembered: the front page (numbered `i`) alone on the right, then 1 beside
    /// 2 and the landscape page 3 beside 4, within its column. Each page is named by the number it
    /// shows; clicking one still goes to it, and Single pages goes back to reading order.
    #[test]
    fn facing_pages_button_shows_spreads() {
        let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        a.run("text.insert", json!({"text": "Cover"})).unwrap();
        a.session.doc.section_mut(0).page_num_format = wordcraft_doc::section::NumFormat::LowerRoman;
        a.run("layout.break", json!({"kind": "nextPage"})).unwrap();
        a.run("text.insert", json!({"text": "Chapter 1"})).unwrap();
        let at = a.session.sel.focus.path.last();
        a.session.doc.section_mut(at).page_num_start = Some(1);
        a.session.doc.section_mut(at).page_num_format = wordcraft_doc::section::NumFormat::Decimal;
        a.run("insert.pageBreak", json!({})).unwrap();
        a.run("text.insert", json!({"text": "Two"})).unwrap();
        a.run("layout.break", json!({"kind": "nextPage"})).unwrap();
        a.run("layout.orientation", json!({"value": "landscape"})).unwrap();
        a.run("text.insert", json!({"text": "Wide table"})).unwrap();
        a.run("layout.break", json!({"kind": "nextPage"})).unwrap();
        a.run("layout.orientation", json!({"value": "portrait"})).unwrap();
        a.run("text.insert", json!({"text": "Four"})).unwrap();
        a.run("ui.navTab", json!({"tab": "pages"})).unwrap();
        assert!(!a.session.doc.settings.mirror_margins);
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(8);
        let at = |h: &egui_kittest::Harness<'_, WordApp>, n: &str| {
            egui_kittest::kittest::Queryable::get_by_role_and_label(h, egui::accesskit::Role::Button, &format!("Page {n}")).rect()
        };
        let (i, p1) = (at(&h, "i"), at(&h, "1"));
        assert!((i.min.y - p1.min.y).abs() < 1.0 && i.max.x < p1.min.x, "in reading order by default");
        egui_kittest::kittest::Queryable::get_by_label(&h, "Facing pages").click();
        h.run_steps(8);
        assert!(two_columns(h.state(), &h.ctx), "the choice is remembered");
        let (i, p1, p2, p3, p4) = (at(&h, "i"), at(&h, "1"), at(&h, "2"), at(&h, "3"), at(&h, "4"));
        assert!((p1.min.y - p2.min.y).abs() < 1.0 && p1.max.x < p2.min.x, "1 on the left faces 2 on the right");
        assert!((i.min.x - p2.min.x).abs() < 1.0 && i.max.y < p1.min.y, "the front page alone, on the right");
        assert!((p3.min.y - p4.min.y).abs() < 1.0 && p3.max.x < p4.min.x, "the landscape page faces 4");
        assert!(p3.width() <= p1.width() + 0.5 && p3.height() < p3.width(), "the landscape page fits its column");
        egui_kittest::kittest::Queryable::get_by_role_and_label(&h, egui::accesskit::Role::Button, "Page 3").click();
        h.run_steps(3);
        assert_eq!(h.state().session.page_hint, 3, "clicking a spread's page goes to it");
        egui_kittest::kittest::Queryable::get_by_label(&h, "Single pages").click();
        h.run_steps(4);
        let (i, p1, p2) = (at(&h, "i"), at(&h, "1"), at(&h, "2"));
        assert!((i.min.y - p1.min.y).abs() < 1.0 && i.max.x < p1.min.x, "in reading order again");
        assert!((i.min.x - p2.min.x).abs() < 1.0 && i.max.y < p2.min.y, "two in a row");
    }

    /// Navigation › Pages shows a thumbnail of every page, labelled with its number, and clicking
    /// one goes to that page.
    #[test]
    fn pages_tab_shows_a_thumbnail_per_page() {
        let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        a.run("text.insert", json!({"text": "First"})).unwrap();
        a.run("insert.pageBreak", json!({})).unwrap();
        a.run("text.insert", json!({"text": "Second"})).unwrap();
        a.run("ui.navTab", json!({"tab": "pages"})).unwrap();
        assert!(a.run("ui.navTab", json!({"tab": "thumbnails"})).is_err(), "an unknown tab is refused");
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        for _ in 0..8 {
            h.step();
        }
        let cache: ThumbCache = h.ctx.data_mut(|d| d.get_temp(egui::Id::new("nav_page_thumbs"))).unwrap_or_default();
        assert_eq!(cache.len(), 2, "both pages have a thumbnail");
        egui_kittest::kittest::Queryable::get_by_role_and_label(&h, egui::accesskit::Role::Button, "Page 2").click();
        for _ in 0..3 {
            h.step();
        }
        assert_eq!(h.state().session.page_hint, 1, "clicking the second thumbnail goes to page 2");
    }
}
