//! The side panel on the right: the side panes (Text, Slides), the selection's panes and the task
//! panes (Animation, Selection, Comments, Design Ideas).

use deckcraft_model::{AnimClass, AnimStart, Fill, ShapeKind};
use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::icons::{self, Icon};
use crate::ribbon::cref_param;
use crate::theme::{self, Tokens};
use crate::{SlideApp, widgets};

mod animation;
mod chart_pane;
mod comments;
mod designer;
mod diagram_pane;
#[cfg(test)]
mod dock_tests;
mod effect_presets;
#[cfg(test)]
pub(crate) mod pane_tools;
mod picture_pane;
mod rows;
mod shape_details;
pub(crate) mod shape_pane;
mod slides_pane;
mod table_pane;
mod thesaurus;

use animation::animation;
pub(crate) use chart_pane::chart_pane;
use comments::{comments, revisions};
use designer::designer;
pub(crate) use diagram_pane::diagram_pane;
pub(crate) use picture_pane::picture_pane;
#[cfg(test)]
use shape_details::{fill_transparency_to_apply, solid_fill_transparency_percent};
pub(crate) use shape_pane::shape_pane;
#[cfg(test)]
pub(crate) use shape_pane::show_tab as show_shape_tab;
pub(crate) use slides_pane::{Tab as SlidesTab, set_tab as set_slides_tab, slides_pane};
pub(crate) use table_pane::table_pane;
use thesaurus::thesaurus;

/// A pane the right-hand dock can show: a task pane (Selection, Comments…) or an object pane
/// that follows the selection (Table, Picture, SmartArt, Chart, Shape).
fn title(id: &str) -> &'static str {
    if let Some(title) = crate::ribbon::pane_title(id) {
        return title;
    }
    match id {
        "animation" => "Animation Pane",
        "selection" => "Selection",
        "comments" => "Comments",
        "designer" => "Design Ideas",
        "thesaurus" => "Thesaurus",
        "revisions" => "Revisions",
        "obj:table" => "Table",
        "obj:picture" => "Picture",
        "obj:smartart" => "Diagram",
        "obj:chart" => "Chart",
        "obj:shape" => "Shape",
        _ => "Pane",
    }
}

/// The strip button's icon for a pane.
fn strip_icon(id: &str) -> Icon {
    if let Some(icon) = crate::ribbon::pane_icon(id) {
        return icon;
    }
    match id {
        "obj:table" => Icon::Table,
        "obj:picture" => Icon::Picture,
        "obj:smartart" => Icon::SmartArt,
        "obj:chart" => Icon::Chart,
        "obj:shape" => Icon::Shapes,
        "comments" | "revisions" => Icon::Comment,
        "animation" => Icon::AnimationPane,
        "selection" => Icon::SelectionPane,
        "designer" => Icon::DesignIdeas,
        "thesaurus" => Icon::Thesaurus,
        _ => Icon::ShapeFill,
    }
}

/// Every pane's width (owner, 2026-12-06, as KhianKrub's and KhitKrub's side panel): one width for
/// all of them, so switching panes never moves the slide; no drag handle.
pub const PANE_W: f32 = 280.0;

/// The task panes (tools): they open from their command or the panel's title menu, with ×.
const TOOLS: [&str; 6] = ["animation", "selection", "comments", "designer", "thesaurus", "revisions"];

/// Whether an object pane shows: while the selection asks for it, unless its × closed it (until
/// the selection no longer asks). While a mouse button is held, and on the frame it is released,
/// it stays as it was, so pressing or dragging a shape doesn't move the slide under the pointer.
fn follow(ctx: &egui::Context, id: &'static str, active: bool) -> bool {
    let (closed, shown) = (egui::Id::unique(("pane_closed", id)), egui::Id::unique(("pane_shown", id)));
    let held = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
    let before = ctx.data(|d| d.get_temp::<bool>(shown).unwrap_or(false));
    let show = if held && before != active {
        before
    } else if active {
        !ctx.data(|d| d.get_temp::<bool>(closed).unwrap_or(false))
    } else {
        ctx.data_mut(|d| d.remove::<bool>(closed));
        false
    };
    ctx.data_mut(|d| d.insert_temp(shown, show));
    show
}

/// Hide the object pane `id` (`"table"`, `"shape"`…) until the selection no longer asks for it.
pub fn close_object_pane(ctx: &egui::Context, id: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("pane_closed", id)), true));
}

/// The side pane (Text, Slides) last shown: the panel shows it when nothing else is open.
fn last_side(ctx: &egui::Context) -> &'static str {
    ctx.data(|d| d.get_temp::<&'static str>(egui::Id::unique("dock_last_side"))).unwrap_or(crate::ribbon::TEXT_PANE)
}

/// The panes open now: the object panes the selection asks for, then the task or side pane
/// (the side pane last used when none is chosen: the panel is never empty).
pub fn open_panes(app: &SlideApp, ctx: &egui::Context) -> Vec<&'static str> {
    let wanted = crate::ribbon::object_panes(app);
    let mut v: Vec<&'static str> = ["table", "picture", "smartart", "chart", "shape"]
        .into_iter()
        .filter(|id| follow(ctx, id, wanted.contains(id)))
        .map(|id| match id {
            "table" => "obj:table",
            "picture" => "obj:picture",
            "smartart" => "obj:smartart",
            "chart" => "obj:chart",
            _ => "obj:shape",
        })
        .collect();
    let chosen = app.ui.pane.as_deref().and_then(|p| TOOLS.into_iter().chain(crate::ribbon::SIDE_PANES).find(|k| *k == p));
    if chosen.is_some_and(|p| crate::ribbon::SIDE_PANES.contains(&p)) {
        set_side_on(ctx);
    }
    match chosen {
        Some(p) => v.push(p),
        None if side_on(ctx) => v.push(last_side(ctx)),
        None => {}
    }
    v
}

/// The pane the dock shows now (`"obj:table"`, `"comments"`, `"text"`…), if any.
pub fn active_pane(ctx: &egui::Context) -> Option<&'static str> {
    ctx.data(|d| d.get_temp::<Option<&'static str>>(egui::Id::unique("dock_active"))).flatten()
}

/// Whether the side panel is hidden (the bar's panel button), as last chosen.
pub fn panel_hidden(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.get_persisted::<bool>(egui::Id::unique("krub_side_panel_hidden"))).unwrap_or(false)
}

/// Hide (`true`) or show the side panel.
pub fn set_panel_hidden(ctx: &egui::Context, hidden: bool) {
    ctx.data_mut(|d| d.insert_persisted(egui::Id::unique("krub_side_panel_hidden"), hidden));
}

/// Whether the side panes (Text, Slides) are in the panel: from the start in the apps
/// ([`crate::SlideApp::open_default_pane`], owner 2026-12-06: the main panel is open by default),
/// or once one is picked. Until then (the test harness) the panel holds only the selection's panes
/// and the tools.
fn side_on(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("krub_side_panes_on"))).unwrap_or(false)
}

fn set_side_on(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("krub_side_panes_on"), true));
}

/// Show or hide the side panel, as the bar's panel button does: hiding hides every pane;
/// showing brings back the pane last shown (the side pane last used when there was none).
pub fn toggle_panel(ctx: &egui::Context) {
    if active_pane(ctx).is_some() {
        set_panel_hidden(ctx, true);
    } else {
        set_panel_hidden(ctx, false);
        set_side_on(ctx);
    }
}

/// The bar's button that shows or hides the side panel (KhianKrub's, original artwork): a window
/// with its right side marked off, filled while the panel shows. Returns whether it was clicked.
pub fn panel_toggle(ui: &mut Ui, ink: Color32, hover: Color32) -> bool {
    let shown = active_pane(ui.ctx()).is_some();
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 5.0, hover);
    }
    let s = 20.0 / 24.0;
    let o = r.center() - vec2(10.0, 10.0);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    let stroke = Stroke::new(1.5, ink);
    if shown {
        ui.painter().rect_filled(Rect::from_min_max(at(15.0, 5.0), at(21.0, 19.0)), 1.5, ink.gamma_multiply(0.55));
    }
    ui.painter().rect_stroke(Rect::from_min_max(at(3.0, 5.0), at(21.0, 19.0)), 2.0, stroke, egui::StrokeKind::Middle);
    ui.painter().line_segment([at(15.0, 5.0), at(15.0, 19.0)], stroke);
    let label = if shown { tl!("Hide Side Panel") } else { tl!("Show Side Panel") };
    let resp = resp.on_hover_text(label);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, shown, label));
    resp.clicked()
}

/// Panes that are part of others now (owner, 2026-12-22): Format Shape and Drawing of the Shape and
/// Picture panes, Format Background of the Slides pane, the SmartArt Text Pane of the Diagram pane. A command, a menu or a script that names one opens the sub-panel that took it over.
pub(crate) const RETIRED: [&str; 4] = ["format", "drawing", "background", "smartart"];

/// Opens the pane that took over the one asked for, when that is one of the [`RETIRED`] ones: the
/// Shape pane, or the Picture pane for a picture, at the sub-panel `format_tab` names; for Format
/// Background the Slides pane's Background; for the Text Pane the Diagram pane's Text.
fn open_retired(app: &mut SlideApp, ctx: &egui::Context) {
    if !app.ui.pane.as_deref().is_some_and(|p| RETIRED.contains(&p)) {
        return;
    }
    if app.ui.pane.as_deref() == Some("background") {
        set_slides_tab(ctx, SlidesTab::Background);
        set_panel_hidden(ctx, false);
        app.ui.pane = Some(crate::ribbon::SLIDES_PANE.into());
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("dock_pick"), Some(crate::ribbon::SLIDES_PANE)));
        return;
    }
    if app.ui.pane.take().as_deref() == Some("smartart") {
        krub_icons::diagram_pane::set_tab(ctx, krub_icons::diagram_pane::Tab::Text);
        if crate::ribbon::object_panes(app).contains(&"smartart") {
            show_object_pane(ctx, "smartart", "obj:smartart");
        } else {
            app.set_status(tl!("Select a Diagram graphic to edit its text.").to_string());
        }
        return;
    }
    let tab = std::mem::take(&mut app.ui.format_tab);
    let selection = app.session.active().map(|d| d.selection.shapes.clone()).unwrap_or_default();
    let panes = crate::ribbon::object_panes(app);
    if selection.is_empty() && !panes.contains(&"shape") {
        app.set_status(tl!("Select a shape to format it.").to_string());
        return;
    }
    let picture = panes.contains(&"picture") && (tab == "picture" || !panes.contains(&"shape"));
    let (id, pane) = if picture { ("picture", "obj:picture") } else { ("shape", "obj:shape") };
    if picture {
        use krub_icons::picture_pane::{Tab, set_tab};
        match tab.as_str() {
            "fill" | "effects" => set_tab(ctx, true, Tab::Style),
            "size" => set_tab(ctx, true, Tab::SizePosition),
            "picture" => set_tab(ctx, true, Tab::Picture),
            _ => {}
        }
    } else {
        use krub_icons::shape_pane::{Tab, set_tab};
        if !panes.contains(&"shape") {
            app.format_for = selection;
        }
        match tab.as_str() {
            "fill" => set_tab(ctx, shape_pane::CAPS, Tab::FillLine),
            "effects" => set_tab(ctx, shape_pane::CAPS, Tab::Effects),
            "text" => set_tab(ctx, shape_pane::CAPS, Tab::Text),
            "size" => set_tab(ctx, shape_pane::CAPS, Tab::SizePosition),
            _ => {}
        }
    }
    show_object_pane(ctx, id, pane);
}

/// Brings object pane `id` (`pane` in the panel's list) to the front, the panel shown.
fn show_object_pane(ctx: &egui::Context, id: &'static str, pane: &'static str) {
    set_panel_hidden(ctx, false);
    ctx.data_mut(|d| {
        d.remove::<bool>(egui::Id::unique(("pane_closed", id)));
        d.insert_temp(egui::Id::unique("dock_pick"), Some(pane));
    });
}

/// The right-hand side panel (owner, 2026-12-06, as KhianKrub's): one pane at a time at one
/// width, floating over the slide's right side. The side pane last used (Text at first) is always
/// there; the selection's pane comes to the front when an object is chosen, but never covers a
/// tool (the Selection pane, Comments…); a tool that is turned on comes to the front. The
/// title is a menu of the panes there are to show; × closes a tool or the selection's pane.
pub fn show(app: &mut SlideApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    if std::mem::take(&mut app.open_side_panel) {
        set_side_on(&ctx);
    }
    open_retired(app, &ctx);
    let (order_id, prev_id) = (egui::Id::unique("dock_order"), egui::Id::unique("dock_prev"));
    let open = open_panes(app, &ctx);
    let prev: Vec<&'static str> = ctx.data(|d| d.get_temp(prev_id)).unwrap_or_default();
    let mut order: Vec<&'static str> = ctx.data(|d| d.get_temp(order_id)).unwrap_or_default();
    let front = |order: &mut Vec<&'static str>, id: &'static str| {
        order.retain(|o| *o != id);
        order.insert(0, id);
    };
    // A tool turned on shows the panel if it was hidden.
    let tool_open = open.iter().any(|id| TOOLS.contains(id));
    if open.iter().any(|id| TOOLS.contains(id) && !prev.contains(id)) && !prev.is_empty() {
        set_panel_hidden(&ctx, false);
    }
    // Of object panes that open together, the most particular (Table, Picture, SmartArt, Chart)
    // ends in front of the general Shape pane; behind a tool they wait.
    for id in open.iter().rev().filter(|id| id.starts_with("obj:") && !prev.contains(id)) {
        if tool_open {
            order.retain(|o| o != id);
            order.push(id);
        } else {
            front(&mut order, id);
        }
    }
    for id in open.iter().filter(|id| !id.starts_with("obj:") && !prev.contains(id)) {
        front(&mut order, id);
    }
    // A pane picked in the title's menu.
    let pick_id = egui::Id::unique("dock_pick");
    if let Some(pick) = ctx.data_mut(|d| d.remove_temp::<Option<&'static str>>(pick_id)).flatten() {
        front(&mut order, pick);
    }
    ctx.data_mut(|d| d.insert_temp(prev_id, open.clone()));
    let active = order.iter().copied().find(|id| open.contains(id)).or_else(|| open.first().copied());
    if let Some(id) = active {
        front(&mut order, id);
        if crate::ribbon::SIDE_PANES.contains(&id) {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("dock_last_side"), id));
        }
    }
    let hidden = panel_hidden(&ctx);
    ctx.data_mut(|d| {
        d.insert_temp(order_id, order);
        d.insert_temp(egui::Id::unique("dock_active"), if hidden { None } else { active });
    });
    // Closing, it slides out with what it showed last.
    let last_id = egui::Id::unique("dock_last_shown");
    let shown = active.filter(|_| !hidden);
    if let Some(id) = shown {
        ctx.data_mut(|d| d.insert_temp(last_id, id));
    }
    let Some(place) = crate::floating::place(app, ui, crate::floating::RIGHT, PANE_W, shown.is_some()) else { return };
    let Some(pane) = shown.or_else(|| ctx.data(|d| d.get_temp::<&'static str>(last_id))) else { return };
    crate::floating::side_pane(app, ui, place, egui::Margin::same(10), |app, ui| {
        title_row(app, ui, pane, &open);
        ui.add_space(6.0);
        let inner_w = ui.available_width();
        egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(("task_pane_scroll", pane)).show(ui, |ui| {
            // The panel has one width (owner, 2026-12-06): its content wraps to it, never widens it.
            ui.set_max_width(inner_w);
            match pane {
                "animation" => animation(app, ui),
                "selection" => crate::selpane::show(app, ui),
                "comments" => comments(app, ui),
                "designer" => designer(app, ui),
                "thesaurus" => thesaurus(app, ui),
                "revisions" => revisions(app, ui),
                side if crate::ribbon::SIDE_PANES.contains(&side) => crate::ribbon::show_pane(app, ui, side),
                obj => {
                    if let Some(obj) = obj.strip_prefix("obj:") {
                        crate::ribbon::object_pane(app, ui, obj);
                    }
                }
            }
        });
    });
}

/// The panel's title row (KhianKrub's): the pane's icon and name as a menu of the panes there
/// are to show (the side panes, the selection's panes, then the tools), and × for a tool or the
/// selection's pane.
fn title_row(app: &mut SlideApp, ui: &mut Ui, pane: &'static str, open: &[&'static str]) {
    let t = Tokens::get(ui.ctx());
    let mut pick: Option<&'static str> = None;
    ui.horizontal(|ui| {
        let label = tl!(title(pane)).to_string();
        let galley = ui.painter().layout_no_wrap(label.clone(), theme::bold(15.0), t.text);
        let w = (galley.size().x + 26.0 + 22.0).min(ui.available_width() - 30.0);
        let (r, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
        if resp.hovered() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)) {
            ui.painter().rect_filled(r, CornerRadius::same(5), t.hover);
        }
        icons::paint_ex(
            ui.painter(),
            Rect::from_center_size(pos2(r.min.x + 13.0, r.center().y), vec2(18.0, 18.0)),
            strip_icon(pane),
            t.text,
            false,
            t.flat_icons,
        );
        let gs = galley.size();
        ui.painter().galley(pos2(r.min.x + 26.0, r.center().y - gs.y / 2.0), galley, t.text);
        widgets::chevron(ui.painter(), pos2(r.max.x - 10.0, r.center().y), 3.5, t.text_dim);
        let resp = resp.on_hover_text(tl!("Choose what this panel shows"));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(230.0);
            let mut item = |ui: &mut Ui, id: &'static str| {
                if widgets::icon_menu_item(ui, strip_icon(id), tl!(title(id)), true).clicked() {
                    pick = Some(id);
                    ui.close();
                }
            };
            for id in crate::ribbon::SIDE_PANES {
                item(ui, id);
            }
            let objects: Vec<&'static str> = open.iter().copied().filter(|id| id.starts_with("obj:")).collect();
            if !objects.is_empty() {
                ui.separator();
                ui.label(egui::RichText::new(tl!("This selection")).small().color(t.text_dim));
                for id in objects {
                    item(ui, id);
                }
            }
            ui.separator();
            ui.label(egui::RichText::new(tl!("Tools")).small().color(t.text_dim));
            for id in ["selection", "animation", "comments", "designer", "thesaurus"] {
                item(ui, id);
            }
        });
        if !crate::ribbon::SIDE_PANES.contains(&pane) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(4), t.hover);
                }
                icons::paint(ui.painter(), r.shrink(4.0), Icon::Close, t.text_dim, false);
                let resp = resp.on_hover_text(tl!("Close"));
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Close")));
                if resp.clicked() {
                    // The panel stays, with the side pane last used.
                    match pane.strip_prefix("obj:") {
                        Some(obj) => close_object_pane(ui.ctx(), obj),
                        None => app.ui.pane = None,
                    }
                }
            });
        }
    });
    if let Some(id) = pick {
        if id.starts_with("obj:") {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("dock_pick"), Some(id)));
        } else {
            app.ui.pane = Some(id.to_string());
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("dock_pick"), Some(id)));
        }
    }
}

fn run(app: &mut SlideApp, id: &str, p: Value) {
    let _ = app.run(id, p);
}

fn scheme(app: &SlideApp) -> deckcraft_color::ColorScheme {
    app.session.active().and_then(|d| d.doc.masters.first().map(|m| m.scheme())).unwrap_or_else(|| deckcraft_model::Theme::default().colors)
}

pub mod animtimeline;
pub mod fillui;
pub mod notes;
pub mod selpane;
#[cfg(test)]
mod smartart_tests;
#[cfg(test)]
mod table_tests;
pub mod thumbs;

#[cfg(test)]
mod background_tests;

#[cfg(test)]
mod effect_presets_tests;

#[cfg(test)]
mod pattern_fill_tests;

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use deckcraft_color::{ColorTransform, SchemeSlot};
    use deckcraft_engine::Session;
    use deckcraft_model::{ColorRef, Fill, ShapeId};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use serde_json::json;

    use super::pane_tools::{boxes, choose, chosen, type_in};
    use super::{fill_transparency_to_apply, solid_fill_transparency_percent};
    use crate::{Services, SlideApp};

    #[test]
    fn solid_fill_transparency_reads_the_alpha_shape_fill_writes() {
        assert_eq!(solid_fill_transparency_percent(None), 0.0);
        assert_eq!(solid_fill_transparency_percent(Some(&Fill::None)), 0.0);
        assert_eq!(solid_fill_transparency_percent(Some(&Fill::Group)), 0.0);
        let plain = Fill::solid(ColorRef::scheme(SchemeSlot::Accent1));
        assert_eq!(solid_fill_transparency_percent(Some(&plain)), 0.0);
        // `shape.fill` transparency 0.4 stores Alpha((1 - 0.4) * 100_000).
        let forty = Fill::solid(ColorRef::scheme(SchemeSlot::Accent1).with(ColorTransform::Alpha(60_000)));
        let p = solid_fill_transparency_percent(Some(&forty));
        assert!((p - 40.0).abs() < 0.01, "{p}");
        let clear = Fill::solid(ColorRef::scheme(SchemeSlot::Accent1).with(ColorTransform::Alpha(0)));
        assert!((solid_fill_transparency_percent(Some(&clear)) - 100.0).abs() < 0.01);
        // A later alpha wins, matching ColorRef::alpha.
        let layered = Fill::solid(ColorRef::scheme(SchemeSlot::Accent1).with(ColorTransform::Alpha(0)).with(ColorTransform::Alpha(60_000)));
        assert!((solid_fill_transparency_percent(Some(&layered)) - 40.0).abs() < 0.01);

        assert_eq!(fill_transparency_to_apply(40.0, 40.0), None);
        assert_eq!(fill_transparency_to_apply(40.005, 40.0), None);
        assert_eq!(fill_transparency_to_apply(f32::NAN, 40.0), None);
        assert_eq!(fill_transparency_to_apply(55.0, 40.0), Some(0.55));
        assert_eq!(fill_transparency_to_apply(0.0, 40.0), Some(0.0));
    }

    fn solid_alpha(app: &SlideApp, id: u32) -> Option<i32> {
        let sh = app.session.active()?.shape(ShapeId(id))?;
        let Fill::Solid { color } = sh.fill.as_ref()? else { return None };
        color.mods.iter().find_map(|m| match m {
            ColorTransform::Alpha(v) => Some(*v),
            _ => None,
        })
    }

    /// What the fill's Transparency boxes show: every one in the pane but the line's, the last.
    fn fill_transparencies(h: &Harness<'_, SlideApp>) -> Vec<String> {
        let mut v = boxes(h, "Transparency");
        assert!(v.pop().is_some(), "the line's Transparency");
        v
    }

    /// Fill's Transparency shows the selected solid's transparency, and opening the pane
    /// (or looking at another shape first) does not write 0% over it.
    #[test]
    fn fill_transparency_follows_the_selection() {
        let mut s = Session::with_new();
        s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
        let a = s.execute("shape.insert", &json!({"preset": "rect", "rect": [40.0, 40.0, 120.0, 80.0]})).unwrap()["id"].as_u64().unwrap() as u32;
        let b = s.execute("shape.insert", &json!({"preset": "rect", "rect": [200.0, 40.0, 120.0, 80.0]})).unwrap()["id"].as_u64().unwrap() as u32;
        s.execute("shape.fill", &json!({"id": a, "color": "accent1", "transparency": 0.0})).unwrap();
        s.execute("shape.fill", &json!({"id": b, "color": "accent1", "transparency": 0.4})).unwrap();
        s.execute("edit.select", &json!({"ids": [a]})).unwrap();
        let mut app = SlideApp::new(s, Services::default());
        app.ui.pane = Some("format".into());
        app.ui.format_tab = "fill".into();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        assert_eq!(fill_transparencies(&h), ["0%"], "an opaque shape");

        h.state_mut().session.execute("edit.select", &json!({"ids": [b]})).unwrap();
        h.run_steps(3);
        assert_eq!(fill_transparencies(&h), ["40%"], "a 40% transparent shape");
        assert_eq!(solid_alpha(h.state(), b), Some(60_000));

        // Going through the box without typing leaves the fill alone.
        h.query_all_by_role_and_label(egui::accesskit::Role::TextInput, "Transparency").next().unwrap().focus();
        h.run_steps(2);
        h.key_press(egui::Key::Tab);
        h.run_steps(2);
        assert_eq!(solid_alpha(h.state(), b), Some(60_000), "a box that only had the focus changes nothing");
        type_in(&mut h, "Transparency", 0, "50");
        assert_eq!(solid_alpha(h.state(), b), Some(50_000));
        assert_eq!(fill_transparencies(&h), ["50%"]);
    }

    /// A blank slide with one selected rectangle, its fill set by `fill` (none for an automatic fill),
    /// at the Shape pane's Fill and Line.
    fn fill_pane(fill: Option<serde_json::Value>) -> Harness<'static, SlideApp> {
        let mut s = Session::with_new();
        s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
        let id = s.execute("shape.insert", &json!({"preset": "rect", "rect": [40.0, 40.0, 120.0, 80.0]})).unwrap()["id"].as_u64().unwrap();
        s.execute("edit.select", &json!({"ids": [id]})).unwrap();
        if let Some(p) = fill {
            s.execute("shape.fill", &p).unwrap();
        }
        let mut app = SlideApp::new(s, Services::default());
        app.ui.pane = Some("format".into());
        app.ui.format_tab = "fill".into();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        h
    }

    fn picture_fill(transparency: f64) -> serde_json::Value {
        let png = deckcraft_render::Image { width: 2, height: 2, pixels: [255, 0, 0, 255].repeat(4) }.to_png();
        json!({"picture": deckcraft_engine::cmd::base64_encode(&png), "transparency": transparency})
    }

    /// Whether Fill shows a colour of its own.
    fn has_fill_color(h: &Harness<'_, SlideApp>) -> bool {
        assert!(h.query_by_label("Line color").is_some(), "the line's colour always shows");
        h.query_by_label("Fill color").is_some()
    }

    /// Fill colour and transparency controls appear only for fill kinds they can actually modify.
    #[test]
    fn fill_color_and_transparency_show_only_where_they_change_the_fill() {
        let gradient = json!({"gradient": {"stops": [[0, "accent1"], [1, "accent2"]], "angle": 90}});
        for (name, fill, color, transparency) in [
            ("automatic", None, true, 1),
            ("solid", Some(json!({"color": "accent2"})), true, 1),
            ("no fill", Some(json!({"none": true})), false, 0),
            // The one Transparency row left is the selected gradient stop's.
            ("gradient", Some(gradient), false, 1),
            ("picture", Some(picture_fill(0.0)), false, 1),
        ] {
            let h = fill_pane(fill);
            assert_eq!(has_fill_color(&h), color, "{name}: the fill's colour");
            assert_eq!(fill_transparencies(&h).len(), transparency, "{name}: Transparency rows");
        }
    }

    /// A picture fill's Transparency shows and edits the picture fill's own transparency.
    #[test]
    fn picture_fill_transparency_shows_the_picture_transparency() {
        let mut h = fill_pane(Some(picture_fill(0.4)));
        let alpha = |h: &Harness<'_, SlideApp>| {
            let doc = h.state().session.active().unwrap();
            match &doc.selected_shapes()[0].fill {
                Some(Fill::Picture(pf)) => pf.alpha,
                other => panic!("expected a picture fill, got {other:?}"),
            }
        };
        assert_eq!(fill_transparencies(&h), ["40%"], "a 40% transparent picture");
        // A click on the row's name must leave the picture's transparency alone.
        let label = h
            .get_all_by_role(egui::accesskit::Role::Label)
            .find(|n| n.value().as_deref() == Some("Transparency"))
            .expect("the Transparency label is there");
        label.click();
        h.run_steps(2);
        assert!(alpha(&h).is_some_and(|a| (a - 0.6).abs() < 1e-9), "{:?}", alpha(&h));
        type_in(&mut h, "Transparency", 0, "25");
        assert!(alpha(&h).is_some_and(|a| (a - 0.75).abs() < 1e-9), "{:?}", alpha(&h));
    }

    /// Slide background fill is one of the Fill options. It has no colour or Transparency
    /// of its own.
    #[test]
    fn slide_background_fill_is_a_fill_option() {
        let mut h = fill_pane(None);
        let fill = |h: &Harness<'_, SlideApp>| h.state().session.active().unwrap().selected_shapes()[0].fill.clone();
        let undo = h.state().session.active().unwrap().history.undo.len();
        choose(&mut h, "Fill type", "Slide background fill");
        assert_eq!(fill(&h), Some(Fill::Background));
        assert_eq!(h.state().session.active().unwrap().history.undo.len(), undo + 1, "one undo step");
        assert_eq!(chosen(&h, "Fill type").as_deref(), Some("Slide background fill"));
        assert!(!has_fill_color(&h), "only the line has a colour");
        assert!(fill_transparencies(&h).is_empty());
        // A shape that already has the background fill shows this option chosen, not Automatic.
        let h = fill_pane(Some(json!({"background": true})));
        assert_eq!(chosen(&h, "Fill type").as_deref(), Some("Slide background fill"));
    }

    /// A picture cannot save a slide background fill, so its Fill options leave it out. A group
    /// that holds a shape keeps the option. (A picture's Fill is a folded section of the Picture
    /// pane's Styles.)
    #[test]
    fn a_picture_has_no_slide_background_fill_option() {
        let pane = |group: bool| {
            let mut s = Session::with_new();
            s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
            let png = deckcraft_render::Image { width: 2, height: 2, pixels: [255, 0, 0, 255].repeat(4) }.to_png();
            let pic =
                s.execute("insert.picture", &json!({"data": deckcraft_engine::cmd::base64_encode(&png), "name": "red.png"})).unwrap()["id"].clone();
            if group {
                let shape = s.execute("shape.insert", &json!({"preset": "rect", "rect": [500.0, 40.0, 120.0, 80.0]})).unwrap()["id"].clone();
                s.execute("edit.select", &json!({"ids": [pic, shape]})).unwrap();
                s.execute("arrange.group", &json!({})).unwrap();
                s.execute("shape.fill", &json!({"color": "#ff0000"})).unwrap();
            }
            let mut app = SlideApp::new(s, Services::default());
            app.ui.pane = Some("format".into());
            app.ui.format_tab = "fill".into();
            let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
                |ui, app: &mut SlideApp| {
                    app.logic(ui.ctx());
                    app.ui(ui);
                },
                app,
            );
            h.run_steps(3);
            h
        };
        let mut h = pane(false);
        assert_eq!(super::active_pane(&h.ctx), Some("obj:picture"));
        krub_icons::picture_pane::set_tab(&h.ctx, true, krub_icons::picture_pane::Tab::Style);
        h.run_steps(3);
        super::pane_tools::fold(&mut h, "Fill");
        super::pane_tools::click(&mut h, egui::accesskit::Role::ComboBox, "Fill type");
        assert!(h.query_by_label("Pattern fill").is_some(), "the Fill options are shown");
        assert!(h.query_by_label("Slide background fill").is_none());
        let mut h = pane(true);
        choose(&mut h, "Fill type", "Slide background fill");
        let st = h.state().session.active().unwrap();
        let group = st.selected_shapes()[0];
        let fills: Vec<_> = group.children().iter().map(|m| m.fill.clone()).collect();
        assert_eq!(fills[1], Some(Fill::Background), "the group's shape takes the fill");
        assert!(matches!(fills[0], Some(Fill::Solid { .. })), "the picture keeps its fill: {:?}", fills[0]);
        assert_eq!(group.fill, None, "the group's own fill is cleared");
        assert_eq!(chosen(&h, "Fill type").as_deref(), Some("Slide background fill"));
        assert!(fill_transparencies(&h).is_empty());
        assert!(!has_fill_color(&h), "only the line has a colour");
    }

    /// A group whose picture uses the group's fill keeps that fill, and still shows Slide
    /// background fill chosen once its shapes have it.
    #[test]
    fn a_group_that_keeps_its_fill_shows_slide_background_fill() {
        let mut s = Session::with_new();
        s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
        let png = deckcraft_render::Image { width: 2, height: 2, pixels: [0, 0, 0, 0].repeat(4) }.to_png();
        let pic = s.execute("insert.picture", &json!({"data": deckcraft_engine::cmd::base64_encode(&png), "name": "clear.png"})).unwrap()["id"]
            .as_u64()
            .unwrap();
        let shape = s.execute("shape.insert", &json!({"preset": "rect", "rect": [500.0, 40.0, 120.0, 80.0]})).unwrap()["id"].as_u64().unwrap();
        s.execute("edit.select", &json!({"ids": [pic, shape]})).unwrap();
        s.execute("arrange.group", &json!({})).unwrap();
        s.execute("shape.fill", &json!({"gradient": {"stops": [[0, "#ff0000"], [1, "#0000ff"]]}})).unwrap();
        s.edit(|doc, _| {
            for slide in &mut doc.slides {
                let slide = std::sync::Arc::make_mut(slide);
                if let Some(p) = slide.shape_mut(ShapeId(pic as u32)) {
                    p.fill = Some(Fill::Group);
                }
            }
            Ok(())
        })
        .unwrap();
        let mut app = SlideApp::new(s, Services::default());
        app.ui.pane = Some("format".into());
        app.ui.format_tab = "fill".into();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        choose(&mut h, "Fill type", "Slide background fill");
        let st = h.state().session.active().unwrap();
        assert!(matches!(st.selected_shapes()[0].fill, Some(Fill::Gradient(_))), "the group keeps the fill its picture uses");
        assert_eq!(st.shape(ShapeId(shape as u32)).unwrap().fill, Some(Fill::Background));
        assert_eq!(chosen(&h, "Fill type").as_deref(), Some("Slide background fill"));
        assert!(h.query_by_label("Rotate with shape").is_none(), "no editor for the group's kept gradient");
        assert!(fill_transparencies(&h).is_empty());
        assert!(!has_fill_color(&h), "only the line has a colour");
    }
}

#[cfg(test)]
mod thesaurus_tests;
