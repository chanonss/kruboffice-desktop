//! Title bar, ribbon tabs and the ribbon card with every tab's groups.

use deckcraft_engine::Target;
use deckcraft_model::{ShapeId, ShapeKind, anim::AnimClass};
use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::SlideApp;
use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};
use crate::widgets::{
    self, RIBBON_H, big_button, big_button_ex, color_split, dropdown, group, icon_toggle, rows, small_button, small_button_ex, small_button_named,
};

mod animations;
mod arrange;
mod chart;
mod design;
mod draw;
mod galleries;
mod home;
mod insert;
mod masters;
pub(crate) mod picture_format;
mod playback;
mod review;
mod shape_format;
mod side_panels;
mod slide_show;
mod smartart;
mod table;
mod title_bar;
mod transitions;
mod view;

use animations::animations;
pub use animations::paint_anim_tile;
#[cfg(test)]
use animations::{animation_effect_rows, marked_options, text_build_id};
pub use arrange::{align_menu, align_to_slide, arrange_menu};
use chart::chart_design;
use design::design;
pub use design::paint_theme_tile;
use draw::draw;
pub use galleries::{cref_param, effects_menu, outline_menu, paint_preset, shapes_gallery};
pub use home::font_families;
use home::home;
use insert::insert;
pub use insert::table_grid_picker;
use masters::{handout_master, notes_master, slide_master};
use picture_format::picture_format;
use playback::playback;
use review::review;
use shape_format::shape_format;
pub use side_panels::{DRAWING_PANE, SIDE_PANES, SLIDES_PANE, TEXT_PANE, open_side_pane, pane_face_button, pane_icon, pane_title, show_pane};
use slide_show::{record, slide_show};
use smartart::smartart_design;
pub use table::paint_table_style;
use table::{table_design, table_layout};
pub use title_bar::{MAC_CONTENT_LEFT, MAC_TITLE_BAR, TITLE_H, title_bar};
/// Where the apps put the macOS traffic lights' centres (`krub_icons::chrome::MAC_LIGHTS_CENTRE_Y`).
pub const MAC_LIGHTS_CENTRE_Y: f32 = krub_icons::chrome::MAC_LIGHTS_CENTRE_Y;
#[cfg(test)]
use title_bar::{MAC_LIGHT, MAC_LIGHT_PITCH, MAC_LIGHTS_LEFT, title_geometry};
pub use transitions::paint_transition_tile;
#[cfg(test)]
use transitions::transition_effect_rows;
use transitions::transitions;
use view::view;

/// Is engine command `id` enabled right now?
/// Whether `id` names an engine or UI command.
pub fn known(id: &str) -> bool {
    deckcraft_engine::find_command(id).is_some() || crate::UI_COMMANDS.iter().any(|c| c.0 == id)
}

pub fn enabled(app: &SlideApp, id: &str) -> bool {
    match deckcraft_engine::find_command(id) {
        Some(c) => (c.enabled)(&app.session).is_ok(),
        None => crate::UI_COMMANDS.iter().any(|c| c.0 == id),
    }
}

fn run(app: &mut SlideApp, id: &str, p: Value) {
    let _ = app.run(id, p);
}

/// Which contextual tabs apply to the selection.
/// The contextual tabs showing now (tests).
#[cfg(test)]
pub fn contextual_tabs_for_tests(app: &SlideApp) -> Vec<&'static str> {
    contextual(app)
}

fn contextual(app: &SlideApp) -> Vec<&'static str> {
    let mut v = vec![];
    let Some(st) = app.session.active() else { return v };
    if st.selection.target == Target::Handout {
        v.push("Handout Master");
    } else if st.selection.target == Target::NotesMaster {
        v.push("Notes Master");
    } else if st.selection.target != Target::Slides {
        v.push("Slide Master");
    }
    // A shape's, picture's, table's, SmartArt graphic's and chart's commands are in the
    // right-hand pane ([`object_panes`]), not in contextual tabs (owner, 2026-11-16).
    let shapes = st.selected_shapes();
    if shapes.iter().any(|s| matches!(s.kind, ShapeKind::Media(_))) {
        v.push("Playback");
    }
    v
}

/// The object panes the selection asks for, in the dock strip's order: what used to be the
/// Shape Format, Picture Format, Table Design and Layout, SmartArt Design and Chart Design tabs.
pub fn object_panes(app: &SlideApp) -> Vec<&'static str> {
    let mut v = vec![];
    let Some(st) = app.session.active() else { return v };
    let shapes = st.selected_shapes();
    if shapes.iter().any(|s| matches!(s.kind, ShapeKind::Table(_))) || st.selection.text.as_ref().is_some_and(|t| t.cell.is_some()) {
        v.push("table");
    }
    if shapes.iter().any(|s| matches!(s.kind, ShapeKind::Picture { .. })) {
        v.push("picture");
    }
    if deckcraft_engine::cmd::smartart::selected(st).is_some() {
        v.push("smartart");
    }
    if shapes.iter().any(|s| matches!(s.kind, ShapeKind::Chart(_))) {
        v.push("chart");
    }
    if shapes.iter().any(|s| matches!(s.kind, ShapeKind::Shape | ShapeKind::Group { .. } | ShapeKind::Connector { .. }))
        || st.selection.text.as_ref().is_some_and(|t| t.cell.is_none())
    {
        v.push("shape");
    }
    v
}

/// An object pane's commands: the former contextual tab's groups, wrapped to the pane's width.
pub fn object_pane(app: &mut SlideApp, ui: &mut Ui, id: &str) {
    crate::widgets::in_pane(|| match id {
        "table" => {
            table_design(app, ui);
            table_layout(app, ui);
        }
        "picture" => picture_format(app, ui),
        "smartart" => smartart_design(app, ui),
        "chart" => crate::panels::chart_pane(app, ui),
        _ => crate::panels::shape_pane(app, ui),
    });
}

/// The chart pane's Chart sub-panel: the former Chart Design tab's groups.
pub fn chart_design_pane(app: &mut SlideApp, ui: &mut Ui) {
    crate::widgets::in_pane(|| chart_design(app, ui));
}

/// The Shape pane's PhutKrub sections after the shared ones: Insert Shapes, Quick Styles, WordArt
/// Styles, Accessibility and More Formatting (the former Shape Format tab without what the shared
/// Area, Line, Effect and Position and Size sections cover).
pub fn shape_extras(app: &mut SlideApp, ui: &mut Ui) {
    crate::widgets::in_pane(|| shape_format(app, ui));
}

const TABS: [&str; 10] = ["Home", "Insert", "Draw", "Design", "Transitions", "Animations", "Slide Show", "Record", "Review", "View"];

/// The tabs the strip shows: Draw only once it is turned on in File › Options › General.
fn visible_tabs(app: &SlideApp) -> Vec<&'static str> {
    TABS.iter().copied().filter(|t| *t != "Draw" || app.ui.show_draw_tab).collect()
}

/// Height of a tab's pill on the strip (RIBBON.2, as in KhianKrub).
const TAB_PILL_H: f32 = krub_icons::chrome::TAB_PILL_H;

/// Tab row and the ribbon card.
pub fn show(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let b = t.on_band();
    let ctx_tabs = contextual(app);
    let tabs = visible_tabs(app);
    if !tabs.contains(&app.ui.tab.as_str()) && !ctx_tabs.contains(&app.ui.tab.as_str()) {
        app.ui.tab = "Home".into();
    }
    // The KrubOffice heights (`krub_icons::chrome`): the tab strip, and the ribbon under it.
    // The one bar (owner, 2026-11-18): the title bar and the tab strip in one row, room above the
    // tabs; on macOS they start after the traffic lights.
    let bar_h = krub_icons::chrome::ONE_BAR_H;
    let gap = krub_icons::chrome::ONE_BAR_GAP;
    // As much room under the tabs' row as above it, so the row sits in the bar's middle; the
    // active tab reaches down through it into the ribbon.
    let foot = krub_icons::chrome::ONE_BAR_FOOT;
    let ribbon_h = crate::ribbon_layout::RIBBON_H;
    let h = if app.ui.ribbon_collapsed { bar_h } else { bar_h + ribbon_h };
    let (_, left, _) = title_bar::title_geometry(app.integrated_titlebar);
    egui::Panel::top("ribbon").exact_size(h).show_separator_line(false).frame(egui::Frame::NONE.fill(t.card)).show(ui, |ui| {
        let rect = ui.max_rect();
        // The coral band is the whole bar; the ribbon below it is white and has no outline, so the
        // active tab runs on into it.
        let band_rect = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + bar_h));
        let strip = Rect::from_min_max(pos2(rect.min.x, rect.min.y + gap), pos2(rect.max.x, band_rect.bottom() - foot));
        ui.painter().rect_filled(band_rect, CornerRadius::ZERO, t.band);
        title_bar::window_drag(ui, band_rect);
        // Tabs. File comes first and opens the File tab's full-window view (Backstage), as in
        // PowerPoint.
        let mut x = rect.min.x + left.max(12.0);
        let y = strip.min.y;
        {
            let w = ui.fonts_mut(|f| f.layout_no_wrap(tl!("File").to_string(), theme::font(13.5), b.text).size().x) + 18.0;
            let r = Rect::from_min_size(pos2(x, y), vec2(w, strip.height()));
            let resp = ui.interact(r, ui.scope_id().with("tab_file"), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("File")));
            if resp.hovered() {
                ui.painter().rect_filled(r.shrink2(vec2(2.0, 2.0)), CornerRadius::same(4), b.hover);
            }
            ui.painter().text(r.center(), Align2::CENTER_CENTER, tl!("File"), theme::font(13.5), b.text);
            if resp.on_hover_text(tl!("File (Alt+F)")).clicked() {
                app.open_backstage(crate::backstage::Page::Home);
            }
            x += w + 2.0;
        }
        // The Quick Access Toolbar follows File (owner, 2026-11-18): Undo and Redo by default.
        let qat_w = title_bar::quick_access_width(app);
        let qat = Rect::from_min_size(pos2(x + 2.0, strip.min.y), vec2(qat_w, strip.height()));
        let drawn = ui
            .scope_builder(egui::UiBuilder::new().max_rect(qat).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                title_bar::bar_quick_access(app, ui)
            })
            .response
            .rect;
        // The tabs start after what the toolbar really drew, so they never overlap it.
        x = qat.right().max(drawn.right()) + 6.0;
        let right_row = Rect::from_min_max(pos2(x, strip.min.y), pos2(strip.max.x - 10.0, strip.max.y));
        let action_left = ui
            .scope_builder(egui::UiBuilder::new().max_rect(right_row).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                theme::band_ui(ui);
                title_bar::bar_right(app, ui)
            })
            .inner;
        // The file pill keeps at least its narrowest width after the tabs.
        let pill_room = krub_icons::chrome::PILL_MIN_W + 2.0 * krub_icons::chrome::PILL_MARGIN;
        // While choosing a tab by number the numbers show, even when hidden in Options.
        let show_numbers = app.ui.show_ribbon_tab_numbers || app.tab_keys.choosing;
        let all: Vec<(&str, bool)> = tabs.iter().map(|s| (*s, false)).chain(ctx_tabs.iter().map(|s| (*s, true))).collect();
        app.keytip_tabs = all.iter().map(|(name, _)| *name).collect();
        let font = theme::font(13.5);
        let metrics: Vec<_> = all
            .iter()
            .map(|(name, contextual)| {
                let w = ui.fonts_mut(|f| f.layout_no_wrap(tl!(name).to_string(), theme::bold(13.5), b.text).size().x) + 24.0;
                let priority = if app.ui.tab == *name { 2 } else { u8::from(*contextual) };
                (w + if show_numbers { crate::ribbon_layout::TAB_BADGE_SPACE } else { 0.0 }, priority)
            })
            .collect();
        let row = Rect::from_min_size(pos2(strip.left(), strip.min.y), vec2(strip.width(), strip.height()));
        let (slots, overflow) = crate::ribbon_layout::tab_slots(row, x, action_left - 4.0 - pill_room, &metrics, app.ui.ribbon_tabs_centered);
        let tabs_end = slots.iter().flatten().chain(overflow.iter()).map(|r| r.right()).fold(x, f32::max);
        for (index, ((name, contextual), slot)) in all.iter().copied().zip(&slots).enumerate() {
            let Some(r) = *slot else { continue };
            let shown = tl!(name);
            let resp = ui.interact(r, ui.scope_id().with(("tab", name)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, shown));
            let active = app.ui.tab == name;
            // Each tab is its own pill (RIBBON.2, owner 2026-12-06, as in KhianKrub): the active
            // one filled in the ribbon's white, the others clear until hovered.
            let pill = Rect::from_center_size(r.center(), vec2(r.width(), TAB_PILL_H));
            if active {
                ui.painter().rect_filled(pill, TAB_PILL_H / 2.0, t.card);
            } else if resp.hovered() {
                ui.painter().rect_filled(pill, TAB_PILL_H / 2.0, b.hover);
            }
            // Contextual tabs are gold on the band; the active tab is a white pill with a coral name.
            let col = if active {
                if t.dark { t.text } else { t.band_ink }
            } else if contextual {
                b.accent
            } else {
                b.text
            };
            let f = if active { theme::bold(13.5) } else { font.clone() };
            // While choosing a tab its number turns gold.
            let choosing = app.tab_keys.choosing;
            crate::ribbon_layout::tab_label(
                ui.painter(),
                r,
                shown,
                f,
                col,
                show_numbers.then_some((index + 1, t.band_ink)),
                choosing.then_some(b.accent),
            );
            if resp.clicked() {
                if active {
                    app.ui.ribbon_collapsed = !app.ui.ribbon_collapsed;
                } else {
                    app.ui.tab = name.to_string();
                    app.ui.ribbon_collapsed = false;
                }
            }
            if resp.double_clicked() {
                app.ui.ribbon_collapsed = !app.ui.ribbon_collapsed;
            }
        }
        if let Some(rect) = overflow {
            let response = ui.interact(rect, ui.scope_id().with("more_tabs"), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("More tabs")));
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, "»", font, b.text);
            egui::Popup::menu(&response.on_hover_text(tl!("More tabs"))).show(|ui| {
                for ((name, _), slot) in all.iter().copied().zip(slots) {
                    if slot.is_none() && ui.button(tl!(name)).clicked() {
                        app.ui.tab = name.to_string();
                        app.ui.ribbon_collapsed = false;
                        ui.close();
                    }
                }
            });
        }
        // The file pill, centred between the last tab and the right end.
        title_bar::file_pill(app, ui, krub_icons::chrome::pill_area(strip, tabs_end, action_left - 8.0));
        if app.ui.ribbon_collapsed {
            return;
        }
        // The white ribbon.
        let card = Rect::from_min_max(pos2(rect.min.x + 8.0, rect.min.y + bar_h), pos2(rect.max.x - 8.0, rect.min.y + bar_h + ribbon_h));
        ui.painter().line_segment([pos2(rect.min.x, rect.max.y - 0.5), pos2(rect.max.x, rect.max.y - 0.5)], Stroke::new(1.0, t.card_border));
        let margin = crate::ribbon_layout::CONTENT_MARGIN;
        let inner = Rect::from_min_size(
            pos2(rect.min.x + margin, card.min.y + crate::ribbon_layout::RIBBON_PAD),
            vec2((rect.width() - 2.0 * margin).max(0.0), RIBBON_H),
        );
        let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        cui.set_clip_rect(inner.expand2(vec2(0.0, 3.0)));
        let tab = app.ui.tab.clone();
        let request_id = cui.make_persistent_id(("ribbon_scroll_request", tab.as_str()));
        let requested = cui.ctx().data_mut(|d| d.remove_temp::<f32>(request_id));
        let previous_offset = requested.unwrap_or_else(|| app.ribbon_scroll.get(&tab).copied().map(f32::from_bits).unwrap_or(0.0));
        // Reserve a left chevron gutter only after scrolling away from the start. Paste then
        // starts at the same 8 px content margin as KhianKrub, while the chevrons still have
        // their own hit targets outside the visible command buttons.
        let edge = 18.0_f32.min(inner.width() * 0.25);
        let left_edge = if previous_offset > 1.0 { edge } else { 0.0 };
        let scroll_rect = Rect::from_min_max(pos2(inner.left() + left_edge, inner.top()), pos2(inner.right() - edge, inner.bottom()));
        let mut sui = ui.new_child(
            egui::UiBuilder::new().max_rect(scroll_rect).ui_stack_info(egui::UiStackInfo::default().with_tag(crate::ribbon_layout::RIBBON_COMMANDS)),
        );
        sui.set_clip_rect(scroll_rect.expand2(vec2(0.0, 3.0)));
        // The card used to clip a too-wide group row with no way to reach the rest. A horizontal
        // scroll area plus edge chevrons keeps every group reachable at the default 1440 px
        // window, including Home's Editing group (Replace Fonts…). The bar is hidden; the
        // chevrons are the visible overflow control and are accessible buttons of their own.
        // SIZEGUARD.1: a line wider than the window scrolls with the mouse wheel as well as the
        // chevrons; keep the floating scrollbar hidden so hovering the bottom of the ribbon does
        // not expand a dark bar over the toolbar.
        sui.style_mut().always_scroll_the_only_direction = true;
        let mut area = egui::ScrollArea::horizontal().id_salt(("ribbon_scroll", tab.as_str()));
        if let Some(offset) = requested {
            area = area.horizontal_scroll_offset(offset);
        }
        let scroll =
            area.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink([false, false]).show(&mut sui, |ui| {
                ui.set_min_height(RIBBON_H);
                // One line, every control on its middle (owner, 2026-12-06, as KhitKrub): egui
                // centres a row's controls in a row as tall as `interact_size.y` when it starts,
                // and a taller control makes the rest of that row taller (lower). So the line
                // starts at its full height, and every row inside it at a button's height.
                ui.spacing_mut().interact_size.y = RIBBON_H;
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = crate::ribbon_layout::SMALL_H;
                    ui.set_min_height(RIBBON_H);
                    ui.spacing_mut().item_spacing.x = 2.0;
                    // Accent colours on the ribbon's icons (style A, owner 2026-11-25), as in
                    // KhianKrub; flat icons on the band and disabled buttons stay one colour.
                    let ctx = ui.ctx().clone();
                    krub_icons::tabler_colour::with_colour(&ctx, !t.flat_icons, || match tab.as_str() {
                        "Home" => home(app, ui),
                        "Insert" => insert(app, ui),
                        "Draw" => draw(app, ui),
                        "Design" => design(app, ui),
                        "Transitions" => transitions(app, ui),
                        "Animations" => animations(app, ui),
                        "Slide Show" => slide_show(app, ui),
                        "Record" => record(app, ui),
                        "Review" => review(app, ui),
                        "View" => view(app, ui),
                        "Playback" => playback(app, ui),
                        "Slide Master" => slide_master(app, ui),
                        "Handout Master" => handout_master(app, ui),
                        "Notes Master" => notes_master(app, ui),
                        _ => {}
                    });
                });
            });
        let r = scroll.inner_rect;
        // A gallery sized from this reads it on the next frame, so a change (a resize, a tab
        // shown for the first time) asks for one; within half a point it is the same layout.
        let spare = r.width() - scroll.content_size.x;
        let moved = ui.ctx().data_mut(|d| {
            let was = d.get_temp::<f32>(spare_room_id(&tab));
            d.insert_temp(spare_room_id(&tab), spare);
            was.is_none_or(|was| (was - spare).abs() > 0.5)
        });
        if moved {
            ui.ctx().request_repaint();
        }
        let overflow = (scroll.content_size.x - r.width()).max(0.0);
        let offset = scroll.state.clamped_offset().x;
        // Record the rendered offset for `InputTarget`: the same window point hits a different
        // button when the ribbon scrolls between queueing and delivering a control click.
        app.ribbon_scroll.insert(tab.clone(), offset.to_bits());
        let step = 160.0;
        let mut next = None;
        if offset > 1.0 {
            let left = Rect::from_min_max(pos2((r.left() - edge).max(inner.left()), r.top()), pos2(r.left(), r.bottom()));
            if edge_cue(&mut cui, left, "‹", "Scroll ribbon left", &t) {
                next = Some(offset - step);
            }
        }
        if overflow - offset > 1.0 {
            let right = Rect::from_min_max(pos2(r.right(), r.top()), pos2((r.right() + edge).min(inner.right()), r.bottom()));
            if edge_cue(&mut cui, right, "›", "Scroll ribbon right", &t) {
                next = Some(offset + step);
            }
        }
        if let Some(x) = next {
            ui.ctx().data_mut(|d| d.insert_temp(request_id, x.clamp(0.0, overflow)));
            ui.ctx().request_repaint();
        }
    });
}

fn spare_room_id(tab: &str) -> egui::Id {
    egui::Id::unique(("ribbon_spare_room", tab))
}

/// The width the tab's groups left free in the ribbon on the last frame it was drawn; negative
/// when they ran past its edge. A gallery that gives way to the groups after it sizes itself
/// from this.
pub(super) fn spare_room(ctx: &egui::Context, tab: &str) -> Option<f32> {
    ctx.data(|d| d.get_temp::<f32>(spare_room_id(tab)))
}

/// A chevron over a ribbon edge that scrolls it; `true` on the frame it is clicked.
fn edge_cue(ui: &mut Ui, rect: Rect, glyph: &str, hint: &str, t: &Tokens) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with(glyph), Sense::click()).on_hover_text(hint);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    let ink = if resp.hovered() { t.text } else { t.text_dim };
    ui.painter().rect_filled(rect, CornerRadius::ZERO, t.card);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, egui::FontId::proportional(18.0), ink);
    resp.clicked()
}

/// Draw a large ribbon command button, honour its enabled state, run the command on click, and
/// attach its menu.
fn big(app: &mut SlideApp, ui: &mut Ui, icon: Icon, label: &str, id: &str, p: Value) {
    let en = enabled(app, id);
    let r = crate::widgets::own_tip(|| big_button(ui, icon, label, en));
    if id == "insert.dateTime" {
        let name = label.replace('\n', " ");
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, en, &name));
    }
    let r = r.on_hover_text(tip(id, label));
    if r.clicked() {
        run(app, id, p.clone());
    }
    crate::qat::ribbon_menu(app, &r, icon, label, id, &p);
}

fn small(app: &mut SlideApp, ui: &mut Ui, icon: Icon, label: &str, id: &str, p: Value) {
    let en = enabled(app, id);
    let r = crate::widgets::own_tip(|| small_button(ui, icon, label, en, false)).on_hover_text(tip(id, label));
    if r.clicked() {
        run(app, id, p.clone());
    }
    crate::qat::ribbon_menu(app, &r, icon, label, id, &p);
}

fn toggle(app: &mut SlideApp, ui: &mut Ui, icon: Icon, label: &str, id: &str, on: bool) {
    let en = enabled(app, id);
    if icon_toggle(ui, icon, &tip(id, label), en, on).clicked() {
        run(app, id, json!({}));
    }
}

fn tip(id: &str, label: &str) -> String {
    let sc = deckcraft_engine::find_command(id).and_then(|c| c.shortcut).or_else(|| crate::UI_COMMANDS.iter().find(|c| c.0 == id).and_then(|c| c.2));
    match sc {
        Some(s) => format!("{label} ({})", pretty_shortcut(s)),
        None => label.to_string(),
    }
}

pub fn pretty_shortcut(s: &str) -> String {
    if cfg!(target_os = "macos") {
        s.replace("Cmd+", "⌘").replace("Shift+", "⇧").replace("Alt+", "⌥").replace("Ctrl+", "⌃")
    } else {
        s.replace("Cmd+", "Ctrl+")
    }
}

fn scheme(app: &SlideApp) -> deckcraft_color::ColorScheme {
    app.session.active().and_then(|d| d.doc.masters.first().map(|m| m.scheme())).unwrap_or_else(|| deckcraft_model::Theme::default().colors)
}

/// The formatting state at the selection (bold, size…).
pub fn fmt_state(app: &mut SlideApp) -> Value {
    if app.session.active().is_none_or(|d| d.selection.shapes.is_empty() && d.selection.text.is_none()) {
        return json!({});
    }
    app.session.execute("format.state", &json!({})).unwrap_or_default()
}

/// [`menu_item`] with a picture from the shared set, by name (Rotate's turns and flips).
pub fn picture_menu_item(app: &mut SlideApp, ui: &mut Ui, pic: &str, label: &str, id: &str, p: Value) {
    let en = enabled(app, id);
    let name = if label.is_empty() { "Options" } else { label };
    let r = crate::widgets::small_picture_button_named(ui, pic, label, name, en);
    if r.clicked() {
        run(app, id, p);
        ui.close();
    }
}

pub fn menu_item(app: &mut SlideApp, ui: &mut Ui, icon: Icon, label: &str, id: &str, p: Value) {
    let en = enabled(app, id);
    // A menu row: the icon and its name (small buttons carry no visible name off the panes).
    let r = crate::widgets::icon_menu_item(ui, icon, crate::i18n::t(label), en);
    if r.clicked() {
        run(app, id, p);
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deckcraft_model::anim::TextBuild;

    /// Paints one transition tile and one animation tile and returns the colour of every label.
    fn tile_label_colours(dark: bool) -> Vec<Color32> {
        let ctx = egui::Context::default();
        ctx.set_visuals(if dark { egui::Visuals::dark() } else { egui::Visuals::light() });
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(80.0, 60.0));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint_transition_tile(ui.painter(), r, ("fade", "Fade"));
            paint_anim_tile(ui.painter(), r, "Appear", AnimClass::Entrance, true);
        });
        out.textures_delta.clear();
        out.shapes
            .iter()
            .flat_map(|c| match &c.shape {
                egui::Shape::Text(s) => s.galley.job.sections.iter().map(|x| x.format.color).collect(),
                _ => Vec::new(),
            })
            .collect()
    }

    #[test]
    fn ribbon_tile_labels_follow_the_theme() {
        // #159: the transition and animation tiles were always painted with the light palette,
        // so their labels were dark grey on the dark ribbon.
        let dark = tile_label_colours(true);
        assert_eq!(dark, vec![Tokens::dark().text; 2]);
        let light = tile_label_colours(false);
        assert_eq!(light, vec![Tokens::light().text; 2]);
    }

    fn marked(rows: Vec<(&str, bool)>) -> Vec<&str> {
        rows.into_iter().filter(|(_, on)| *on).map(|(id, _)| id).collect()
    }

    #[test]
    fn effect_options_mark_only_the_stored_choice() {
        assert_eq!(marked(transition_effect_rows("push", Some("l"))), vec!["l"]);
        assert_eq!(transition_effect_rows("push", Some("l")).into_iter().map(|(_, on)| on).collect::<Vec<_>>(), vec![false, false, true, false]);
        assert_eq!(marked(transition_effect_rows("fade", Some("throughBlack"))), vec!["throughBlack"]);
        assert!(marked(transition_effect_rows("push", Some("missing"))).is_empty());
        assert!(transition_effect_rows("none", None).is_empty());
        assert_eq!(marked(transition_effect_rows("cut", Some(""))), vec![""]);
        assert_eq!(marked(animation_effect_rows("fly", AnimClass::Entrance, Some("l"))), vec!["l"]);
        assert!(marked(animation_effect_rows("fly", AnimClass::Entrance, Some("nope"))).is_empty());
        assert!(animation_effect_rows("appear", AnimClass::Entrance, Some("l")).is_empty());
        assert_eq!(marked(marked_options(&["asOne", "byParagraph"], Some(text_build_id(TextBuild::ByParagraph)))), vec!["byParagraph"]);
        assert_eq!(marked(marked_options(&["asOne", "byParagraph"], Some(text_build_id(TextBuild::AsOne)))), vec!["asOne"]);
        assert!(marked(marked_options(&["asOne", "byParagraph"], Some(text_build_id(TextBuild::ByWord)))).is_empty());
    }
}

#[cfg(test)]
mod effects_tests;
#[cfg(test)]
mod fit_tests;
pub mod qat;

#[cfg(test)]
mod master_layout_tests;

#[cfg(test)]
mod icons_popup_tests;

#[cfg(test)]
mod add_animation_menu_tests;

#[cfg(test)]
mod align_tests;

#[cfg(test)]
mod title_bar_tests {
    use super::*;

    #[test]
    fn mac_title_bar_centres_and_clears_the_traffic_lights() {
        let (h, left, control) = title_geometry(true);
        // AppKit centres the lights in its own band, so the bar is that band.
        assert_eq!(h, MAC_TITLE_BAR);
        // Content keeps the same gap after the lights as the lights keep from the top.
        let lights_end = MAC_LIGHTS_LEFT + 2.0 * MAC_LIGHT_PITCH + MAC_LIGHT;
        assert_eq!(left - lights_end, (h - MAC_LIGHT) / 2.0);
        // The tallest controls keep at least 4 pt above and below.
        assert!(control <= h - 8.0);
        // Other platforms keep their system frame and the original bar.
        assert_eq!(title_geometry(false), (TITLE_H, 10.0, 26.0));
    }
}

#[cfg(test)]
mod drawtable_tests;

#[cfg(test)]
mod inktoshape_tests;

#[cfg(test)]
mod picture_styles_tests;

#[cfg(test)]
mod draw_tab_tests {
    use super::*;
    use crate::Services;
    use deckcraft_engine::Session;

    /// The Draw tab is hidden until File › Options › General turns it on; the others keep their order.
    #[test]
    fn the_draw_tab_is_hidden_until_turned_on() {
        let mut app = SlideApp::new(Session::with_new(), Services::default());
        let tabs = visible_tabs(&app);
        assert!(!tabs.contains(&"Draw"));
        assert_eq!(tabs.len(), TABS.len() - 1);
        assert_eq!(tabs.first(), Some(&"Home"));
        app.ui.show_draw_tab = true;
        assert_eq!(visible_tabs(&app), TABS.to_vec());
    }
}
