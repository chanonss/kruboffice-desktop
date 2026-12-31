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
mod design;
mod draw;
mod galleries;
mod home;
pub(crate) use home::layout_submenu_grid;
mod insert;
mod masters;
pub(crate) mod picture_format;
mod playback;
mod review;
mod shape_format;
mod side_panels;
mod slide_show;
mod table;
#[cfg(test)]
mod text_pane_tests;
mod title_bar;
pub(crate) use title_bar::shown_name;
mod transitions;
mod view;

use animations::animations;
pub use animations::paint_anim_tile;
#[cfg(test)]
use animations::{animation_effect_rows, marked_options, text_build_id};
pub use arrange::{align_menu, align_to_slide, arrange_menu};
use design::design;
pub use design::paint_theme_tile;
use draw::draw;
pub(crate) use galleries::smartart_gallery;
pub use galleries::{cref_param, paint_preset, quick_styles, shapes_gallery};
pub use home::font_families;
use home::home;
pub(crate) use home::{new_slide_menu, paint_layout, section_menu};
#[cfg(any(target_os = "macos", test))]
pub(crate) use insert::chart_menu_types;
use insert::insert;
pub use insert::table_grid_picker;
use masters::{handout_master, notes_master, slide_master};
use playback::playback;
use review::review;
pub use shape_format::{edit_shape_menu, merge_menu, text_effects_menu};
#[cfg(test)]
pub(crate) use side_panels::text_page_id;
pub use side_panels::{SIDE_PANES, SLIDES_PANE, TEXT_PANE, open_side_pane, pane_icon, pane_title, show_pane};
use slide_show::{record, slide_show};
pub use table::paint_table_style;
pub(crate) use table::{border_menu, table_style_menu};
pub use title_bar::{MAC_CONTENT_LEFT, MAC_TITLE_BAR, TITLE_H};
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
    if id == "comment.delete" && app.selected_comment().is_none() {
        return false;
    }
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

/// A check box of a ribbon group, with room after its words: on the one-line ribbon the next box, or
/// the capsule's round end, follows them. True when it was changed.
fn check(ui: &mut Ui, on: &mut bool, label: &str) -> bool {
    ui.horizontal(|ui| {
        let changed = ui.checkbox(on, label).changed();
        ui.add_space(8.0);
        changed
    })
    .inner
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
        // Format Shape was asked for on something else (a chart, a table, a video).
        || (!shapes.is_empty() && app.format_for == st.selection.shapes)
    {
        v.push("shape");
    }
    v
}

/// An object pane's commands: the former contextual tab's groups, wrapped to the pane's width.
pub fn object_pane(app: &mut SlideApp, ui: &mut Ui, id: &str) {
    crate::widgets::in_pane(|| match id {
        "table" => crate::panels::table_pane(app, ui),
        "picture" => crate::panels::picture_pane(app, ui),
        "smartart" => crate::panels::diagram_pane(app, ui),
        "chart" => crate::panels::chart_pane(app, ui),
        _ => crate::panels::shape_pane(app, ui),
    });
}

pub(crate) const TABS: [&str; 10] = ["Home", "Insert", "Draw", "Design", "Transitions", "Animations", "Slide Show", "Record", "Review", "View"];

/// The tabs the strip shows: Draw only once it is turned on in File › Settings › General.
fn visible_tabs(app: &SlideApp) -> Vec<&'static str> {
    TABS.iter().copied().filter(|t| *t != "Draw" || app.ui.show_draw_tab).collect()
}

/// Height of a tab's pill on the strip (RIBBON.2, as in KhianKrub).
const TAB_PILL_H: f32 = krub_icons::chrome::TAB_PILL_H;

/// The room above and below the one-line ribbon row (the three apps' shared
/// measures with grouped capsules, 5 px otherwise).
fn body_pads(app: &SlideApp) -> (f32, f32) {
    use krub_icons::chrome::{CAPSULE_LINE_PAD, CAPSULE_LINE_PAD_BELOW};
    let plain = crate::ribbon_layout::RIBBON_PAD;
    if app.ui.ribbon_style.has_bubbles() { (CAPSULE_LINE_PAD, CAPSULE_LINE_PAD_BELOW) } else { (plain, plain) }
}

/// Height of the ribbon icon bar under the tab strip.
fn body_height(app: &SlideApp) -> f32 {
    let (above, below) = body_pads(app);
    above + crate::ribbon_layout::CONTENT_H + below
}

/// Height of the floating translucent ribbon bar when it overlays the canvas (`0.0` when docked).
pub fn floating_top_inset(app: &SlideApp) -> f32 {
    let floating = app.ui.ribbon_style.full_glass()
        && app.session.active().is_some()
        && matches!(app.ui.view, crate::state::ViewMode::Normal | crate::state::ViewMode::Outline | crate::state::ViewMode::Reading);
    if !floating {
        return 0.0;
    }
    let bar_h = krub_icons::chrome::ONE_BAR_H;
    if app.ui.ribbon_collapsed { bar_h } else { bar_h + body_height(app) }
}

/// The floating ribbon's layer.
pub(crate) fn floating_id() -> egui::Id {
    egui::Id::unique("phut_floating_ribbon")
}

/// Floating translucent ribbon painted over the top of the window after the slide canvas.
pub fn show_floating(app: &mut SlideApp, ctx: &egui::Context) {
    let h = floating_top_inset(app);
    if h <= 0.0 {
        return;
    }
    let win = ctx.content_rect();
    let overlay_rect = Rect::from_min_size(win.min, vec2(win.width(), h));
    egui::Area::new(floating_id()).order(egui::Order::Middle).fixed_pos(overlay_rect.min).movable(false).interactable(true).show(ctx, |ui| {
        ui.set_min_size(overlay_rect.size());
        ui.set_max_size(overlay_rect.size());
        show_inner(app, ui, overlay_rect);
    });
}

/// Tab row and the ribbon card (docked mode).
pub fn show(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let bar_h = krub_icons::chrome::ONE_BAR_H;
    let h = if app.ui.ribbon_collapsed { bar_h } else { bar_h + body_height(app) };
    egui::Panel::top("ribbon").exact_size(h).show_separator_line(false).frame(egui::Frame::NONE.fill(t.canvas)).show(ui, |ui| {
        let rect = ui.max_rect();
        show_inner(app, ui, rect);
    });
}

fn show_inner(app: &mut SlideApp, ui: &mut Ui, rect: Rect) {
    let t = Tokens::get(ui.ctx());
    let style = app.ui.ribbon_style;
    let full_glass = style.full_glass();
    let has_bubbles = style.has_bubbles();
    let b = if full_glass { t } else { t.on_band() };
    let ctx_tabs = contextual(app);
    let tabs = visible_tabs(app);
    if !tabs.contains(&app.ui.tab.as_str()) && !ctx_tabs.contains(&app.ui.tab.as_str()) {
        app.ui.tab = "Home".into();
    }
    let bar_h = krub_icons::chrome::ONE_BAR_H;
    let gap = krub_icons::chrome::ONE_BAR_GAP;
    let foot = krub_icons::chrome::ONE_BAR_FOOT;
    let (above, below) = body_pads(app);
    // The capsules reach out of the row, into the room round it.
    let with_room = |row: Rect| Rect::from_min_max(row.min - vec2(0.0, above), row.max + vec2(0.0, below));
    let ribbon_h = body_height(app);
    let (_, left, _) = title_bar::title_geometry(app.integrated_titlebar);
    {
        let band_rect = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + bar_h));
        let strip = Rect::from_min_max(pos2(rect.min.x, rect.min.y + gap), pos2(rect.max.x, band_rect.bottom() - foot));
        if full_glass {
            if floating_top_inset(app) > 0.0 {
                // The same glass as the side panels.
                app.glass.surface(ui.painter(), rect, 0.0, t.dark, app.ui.glass_opacity);
            } else {
                // In the views where nothing runs under it.
                let (tint, alpha) = (krub_glass::tint(t.dark), krub_glass::tint_alpha(t.dark, app.ui.glass_opacity));
                ui.painter().rect_filled(rect, CornerRadius::ZERO, krub_glass::over(tint, alpha, t.canvas));
            }
            krub_icons::chrome::bottom_edge(ui.painter(), rect, t.dark);
        } else {
            ui.painter().rect_filled(band_rect, CornerRadius::ZERO, t.band);
            if !app.ui.ribbon_collapsed {
                let body_rect = Rect::from_min_max(pos2(rect.min.x, rect.min.y + bar_h), rect.max);
                if has_bubbles {
                    crate::glass::paint_glass_veil(ui.painter(), body_rect, t.dark, t.canvas, app.ui.glass_opacity);
                } else {
                    crate::glass::paint_glass_strip(ui.painter(), body_rect, t.dark, t.canvas);
                }
            }
        }
        title_bar::window_drag(ui, band_rect);
        // Left sidebar toggle button (hide/show slide thumbnails), matching KhianKrub's left icon.
        let mut x = rect.min.x + if app.integrated_titlebar { left } else { krub_glass::GAP };
        let y = strip.min.y;
        thumbs_toggle(app, ui, pos2(x, y + (strip.height() - 28.0) * 0.5), &b);
        x += 30.0;
        // Tabs. File comes first and drops its menu (`backstage::menu`).
        {
            let w = ui.fonts_mut(|f| f.layout_no_wrap(tl!("File").to_string(), theme::font(13.5), b.text).size().x) + 18.0;
            let r = Rect::from_min_size(pos2(x, y), vec2(w, strip.height()));
            let resp = ui.interact(r, ui.scope_id().with("tab_file"), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("File")));
            if resp.hovered() {
                ui.painter().rect_filled(r.shrink2(vec2(2.0, 2.0)), CornerRadius::same(4), b.hover);
            }
            ui.painter().text(r.center(), Align2::CENTER_CENTER, tl!("File"), theme::font(13.5), b.text);
            crate::backstage::menu(app, &resp.on_hover_text(tl!("File (Alt+F)")));
            x += w + 2.0;
        }
        // The Quick Access Toolbar follows File (owner, 2026-11-18): Undo and Redo by default.
        let qat_w = title_bar::quick_access_width(app);
        let qat = Rect::from_min_size(pos2(x + 2.0, strip.min.y), vec2(qat_w, strip.height()));
        let drawn = ui
            .scope_builder(egui::UiBuilder::new().max_rect(qat).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                title_bar::bar_quick_access(app, ui, full_glass)
            })
            .response
            .rect;
        // The tabs start after what the toolbar really drew, so they never overlap it.
        x = qat.right().max(drawn.right()) + 6.0;
        let right_row = Rect::from_min_max(pos2(x, strip.min.y), pos2(strip.max.x - 10.0, strip.max.y));
        let action_left = ui
            .scope_builder(egui::UiBuilder::new().max_rect(right_row).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                if !full_glass {
                    theme::band_ui(ui);
                }
                title_bar::bar_right(app, ui, full_glass)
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
            let col = paint_tab_pill(ui.painter(), r, [active, resp.hovered(), contextual], full_glass, &t, &b);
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
        title_bar::file_pill(app, ui, krub_icons::chrome::pill_area(strip, tabs_end, action_left - 8.0), full_glass);
        if app.ui.ribbon_collapsed {
            return;
        }
        let card = Rect::from_min_max(pos2(rect.min.x + 8.0, rect.min.y + bar_h), pos2(rect.max.x - 8.0, rect.min.y + bar_h + ribbon_h));
        let margin = crate::ribbon_layout::CONTENT_MARGIN;
        let inner = Rect::from_min_size(pos2(rect.min.x + margin, card.min.y + above), vec2((rect.width() - 2.0 * margin).max(0.0), RIBBON_H));
        let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        cui.set_clip_rect(with_room(inner));
        let tab = app.ui.tab.clone();
        let request_id = cui.make_persistent_id(("ribbon_scroll_request", tab.as_str()));
        let requested = cui.ctx().data_mut(|d| d.remove_temp::<f32>(request_id));
        let previous_offset = requested.unwrap_or_else(|| app.ribbon_scroll.get(&tab).copied().map(f32::from_bits).unwrap_or(0.0));
        // Reserve a left chevron gutter only after scrolling away from the start. Paste then
        // starts at the same 8 px content margin as KhianKrub, while the chevrons still have
        // their own hit targets outside the visible command buttons.
        let edge = krub_icons::chrome::SCROLL_CUE_W.min(inner.width() * 0.25);
        let customize_w = 26.0_f32.min(inner.width() * 0.15);
        let left_edge = if previous_offset > 1.0 { edge } else { 0.0 };
        let scroll_rect = Rect::from_min_max(
            pos2(inner.left() + left_edge, inner.top()),
            pos2((inner.right() - edge - customize_w - 4.0).max(inner.left() + left_edge), inner.bottom()),
        );
        let mut stack_info = egui::UiStackInfo::default().with_tag(crate::ribbon_layout::RIBBON_COMMANDS);
        if has_bubbles {
            stack_info = stack_info.with_tag(crate::ribbon_layout::RIBBON_BUBBLES);
        }
        let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(scroll_rect).ui_stack_info(stack_info));
        sui.set_clip_rect(with_room(scroll_rect));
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
            let right = Rect::from_min_max(pos2(r.right(), r.top()), pos2((r.right() + edge).min(inner.right() - customize_w - 4.0), r.bottom()));
            if edge_cue(&mut cui, right, "›", "Scroll ribbon right", &t) {
                next = Some(offset + step);
            }
        }
        // Small `⚙` customize button at the right end of the ribbon bar.
        let customize_rect = Rect::from_min_max(pos2(inner.right() - customize_w, inner.top() + 2.0), pos2(inner.right(), inner.bottom() - 2.0));
        if customize_button(&mut cui, customize_rect, app.ui.ribbon_customize_open, &t) {
            app.ui.ribbon_customize_open = !app.ui.ribbon_customize_open;
        }
        if let Some(x) = next {
            ui.ctx().data_mut(|d| d.insert_temp(request_id, x.clamp(0.0, overflow)));
            ui.ctx().request_repaint();
        }
        if app.ui.ribbon_customize_open {
            show_customize_sheet(app, ui.ctx(), rect.bottom() + 8.0, &t);
        }
    }
}

/// The button at the bar's left end that shows or hides the slide thumbnails, as KhianKrub's.
fn thumbs_toggle(app: &mut SlideApp, ui: &mut Ui, at: egui::Pos2, b: &Tokens) {
    let r = Rect::from_min_size(at, vec2(28.0, 28.0));
    let resp = ui.interact(r, ui.scope_id().with("left_sidebar_toggle"), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 5.0, b.hover);
    }
    let s = 20.0 / 24.0;
    let o = r.center() - vec2(10.0, 10.0);
    let pt = |px: f32, py: f32| o + vec2(px * s, py * s);
    let stroke = Stroke::new(1.5, b.text);
    let shown = app.left_shown();
    if shown {
        ui.painter().rect_filled(Rect::from_min_max(pt(3.0, 5.0), pt(9.0, 19.0)), 1.5, b.text.gamma_multiply(0.55));
    }
    ui.painter().rect_stroke(Rect::from_min_max(pt(3.0, 5.0), pt(21.0, 19.0)), 2.0, stroke, egui::StrokeKind::Middle);
    ui.painter().line_segment([pt(9.0, 5.0), pt(9.0, 19.0)], stroke);
    let label = if shown { "ซ่อนแถบสไลด์" } else { "แสดงแถบสไลด์" };
    let resp = resp.on_hover_text(label);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, shown, label));
    if resp.clicked() {
        app.toggle_left();
    }
}

/// Paint the pill of the tab at `r` and return its label's colour.
fn paint_tab_pill(painter: &egui::Painter, r: Rect, [active, hovered, contextual]: [bool; 3], full_glass: bool, t: &Tokens, b: &Tokens) -> Color32 {
    let pill = Rect::from_center_size(r.center(), vec2(r.width(), TAB_PILL_H));
    if active {
        if full_glass {
            let (fill, rim) = if t.dark {
                (Color32::from_rgb(0xF9, 0x73, 0x16), Color32::from_rgba_unmultiplied(255, 255, 255, 48))
            } else {
                (Color32::from_rgb(0xC2, 0x41, 0x0C), Color32::from_rgba_unmultiplied(255, 255, 255, 40))
            };
            painter.rect(pill, TAB_PILL_H / 2.0, fill, Stroke::new(0.8, rim), egui::StrokeKind::Inside);
        } else {
            painter.rect_filled(pill, TAB_PILL_H / 2.0, t.card);
        }
    } else if hovered {
        painter.rect_filled(pill, TAB_PILL_H / 2.0, b.hover);
    }
    // Contextual tabs are gold on the band (or accent on translucent glass); active tab is crisp.
    if active {
        if full_glass {
            Color32::WHITE
        } else if t.dark {
            t.text
        } else {
            t.band_ink
        }
    } else if contextual {
        if full_glass { t.contextual } else { b.accent }
    } else {
        b.text
    }
}

/// A chevron over a ribbon edge that scrolls it; `true` on the frame it is clicked.
fn edge_cue(ui: &mut Ui, rect: Rect, glyph: &str, hint: &str, t: &Tokens) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with(glyph), Sense::click()).on_hover_text(hint);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    krub_icons::chrome::scroll_cue(ui.painter(), rect, glyph == "‹", if resp.hovered() { t.text } else { t.text_dim });
    resp.clicked()
}

/// Small `⚙` button at the right end of the ribbon bar that opens the centered customize sheet.
fn customize_button(ui: &mut Ui, rect: Rect, open: bool, t: &Tokens) -> bool {
    let hint = tl!("Customize Toolbar…");
    let resp = ui.interact(rect, ui.scope_id().with("ribbon_customize_btn"), Sense::click()).on_hover_text(hint);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    let app_color = if t.dark { Color32::from_rgb(0xF9, 0x73, 0x16) } else { Color32::from_rgb(0xC2, 0x41, 0x0C) };
    let (bg, ink) = if open {
        (app_color, Color32::WHITE)
    } else if resp.hovered() {
        (t.hover, t.text)
    } else if t.dark {
        (Color32::from_rgba_unmultiplied(40, 47, 64, 180), t.text_dim)
    } else {
        (Color32::from_rgba_unmultiplied(253, 254, 255, 195), t.text_dim)
    };
    let cr = CornerRadius::same(8);
    ui.painter().rect_filled(rect.shrink(1.0), cr, bg);
    if !open {
        let rim = if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 26) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 18) };
        ui.painter().rect_stroke(rect.shrink(1.0), cr, Stroke::new(0.8, rim), egui::StrokeKind::Inside);
    }
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, "⚙", egui::FontId::proportional(14.0), ink);
    resp.clicked()
}

/// Curated list of customizable buttons for each ribbon tab: `(command_id, label)`.
fn tab_customize_items(tab: &str) -> &'static [(&'static str, &'static str)] {
    match tab {
        "Home" => &[
            ("edit.cut", "Cut"),
            ("edit.copy", "Copy"),
            ("slide.new", "New Slide"),
            ("format.bold", "Bold"),
            ("format.italic", "Italic"),
            ("format.underline", "Underline"),
            ("format.strikethrough", "Strikethrough"),
            ("format.clearFormatting", "Clear Formatting"),
            ("format.bullets", "Bullets"),
            ("format.numbering", "Numbering"),
            ("format.alignLeft", "Align Left"),
            ("format.alignCenter", "Align Center"),
            ("format.alignRight", "Align Right"),
            ("format.justify", "Justify"),
            ("edit.find", "Find"),
            ("edit.replace", "Replace"),
        ],
        "Insert" => &[
            ("slide.new", "New Slide"),
            ("insert.table", "Table"),
            ("insert.picture", "Pictures"),
            ("insert.textBox", "Text Box"),
            ("insert.chart", "Chart"),
            ("insert.smartArt", "Diagram"),
            ("insert.hyperlink", "Link"),
            ("insert.comment", "Comment"),
            ("insert.headerFooter", "Header & Footer"),
            ("insert.dateTime", "Date & Time"),
            ("insert.slideNumber", "Slide Number"),
            ("insert.video", "Video"),
            ("insert.audio", "Audio"),
        ],
        "Design" => &[("slide.size", "Slide Size"), ("view.pane", "Format Background")],
        "Transitions" => &[("transition.preview", "Preview"), ("transition.applyAll", "Apply To All")],
        "Animations" => &[("anim.preview", "Preview"), ("anim.pane", "Animation Pane")],
        "Slide Show" => &[
            ("show.fromBeginning", "From Beginning"),
            ("show.fromCurrent", "From Current Slide"),
            ("show.setup", "Set Up Slide Show"),
            ("slide.hide", "Hide Slide"),
        ],
        "Review" => &[
            ("review.spellcheck", "Spelling"),
            ("insert.comment", "New Comment"),
            ("review.prevComment", "Previous"),
            ("review.nextComment", "Next"),
        ],
        "View" => &[
            ("view.normal", "Normal"),
            ("view.outline", "Outline View"),
            ("view.sorter", "Slide Sorter"),
            ("view.notesPage", "Notes Page"),
            ("view.reading", "Reading View"),
            ("view.ruler", "Ruler"),
            ("view.gridlines", "Gridlines"),
            ("view.guides", "Guides"),
            ("view.fit", "Fit to Window"),
        ],
        _ => &[("edit.cut", "Cut"), ("edit.copy", "Copy"), ("slide.new", "New Slide")],
    }
}

/// Centered translucent macOS-style toolbar customize sheet right below the ribbon.
fn show_customize_sheet(app: &mut SlideApp, ctx: &egui::Context, top_y: f32, t: &Tokens) {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.ui.ribbon_customize_open = false;
        return;
    }
    let screen = ctx.content_rect();
    let sheet_w = 760.0_f32.min((screen.width() - 32.0).max(320.0));
    let left_x = (screen.center().x - sheet_w * 0.5).max(screen.left() + 16.0);
    let app_color = if t.dark { Color32::from_rgb(0xF9, 0x73, 0x16) } else { Color32::from_rgb(0xC2, 0x41, 0x0C) };
    let sheet_fill = if t.dark { Color32::from_rgba_unmultiplied(32, 37, 50, 242) } else { Color32::from_rgba_unmultiplied(252, 253, 255, 244) };
    let sheet_border = if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 36) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 24) };
    let shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: if t.dark { Color32::from_black_alpha(120) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 42) },
    };
    let frame = egui::Frame::NONE
        .fill(sheet_fill)
        .stroke(Stroke::new(1.0, sheet_border))
        .corner_radius(CornerRadius::same(14))
        .shadow(shadow)
        .inner_margin(egui::Margin::symmetric(20, 16));

    let tab = app.ui.tab.clone();
    let items = tab_customize_items(&tab);
    let is_thai = crate::i18n::current().is_thai();
    let header_text = if is_thai {
        "ลากปุ่มที่ต้องการขึ้นไปวางบนแถบเครื่องมือ..."
    } else {
        "Drag your favorite items into the toolbar…"
    };

    egui::Area::new(egui::Id::unique("phutkrub_ribbon_customize_sheet")).order(egui::Order::Foreground).fixed_pos(pos2(left_x, top_y)).show(
        ctx,
        |ui| {
            frame.show(ui, |ui| {
                ui.set_width(sheet_w - 40.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(header_text).font(theme::bold(14.0)).color(t.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(tl!(&tab)).size(12.0).color(t.text_dim));
                    });
                });
                ui.add_space(10.0);
                let tile_w = 136.0;
                let tile_h = 34.0;
                let cols = ((sheet_w - 40.0) / (tile_w + 8.0)).floor().max(2.0) as usize;
                egui::Grid::new("phutkrub_customize_grid").spacing(vec2(8.0, 8.0)).show(ui, |ui| {
                    for (idx, (id, label)) in items.iter().enumerate() {
                        let visible = !app.ui.hidden_ribbon_items.contains(*id);
                        let (tile_rect, resp) = ui.allocate_exact_size(vec2(tile_w, tile_h), Sense::click());
                        let tile_bg = if visible {
                            if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 18) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 10) }
                        } else if resp.hovered() {
                            t.hover
                        } else {
                            Color32::TRANSPARENT
                        };
                        let tile_stroke = if resp.hovered() { Stroke::new(1.0, app_color) } else { Stroke::new(0.8, sheet_border) };
                        ui.painter().rect(tile_rect, CornerRadius::same(8), tile_bg, tile_stroke, egui::StrokeKind::Inside);
                        let badge_center = pos2(tile_rect.left() + 16.0, tile_rect.center().y);
                        let badge_bg = if visible { app_color } else { t.control };
                        let badge_fg = if visible { Color32::WHITE } else { t.text_dim };
                        ui.painter().circle_filled(badge_center, 8.5, badge_bg);
                        ui.painter().text(
                            badge_center,
                            Align2::CENTER_CENTER,
                            if visible { "−" } else { "+" },
                            egui::FontId::proportional(12.0),
                            badge_fg,
                        );
                        ui.painter().text(
                            pos2(tile_rect.left() + 30.0, tile_rect.center().y),
                            Align2::LEFT_CENTER,
                            tl!(label),
                            theme::font(12.0),
                            if visible { t.text } else { t.text_dim },
                        );
                        if resp.clicked() {
                            if visible {
                                app.ui.hidden_ribbon_items.insert((*id).to_string());
                            } else {
                                app.ui.hidden_ribbon_items.remove(*id);
                            }
                        }
                        if (idx + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let reset_label = tl!("Reset");
                    if ui.button(reset_label).clicked() {
                        for (id, _) in items {
                            app.ui.hidden_ribbon_items.remove(*id);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let done_btn = egui::Button::new(egui::RichText::new(tl!("Done")).font(theme::bold(13.0)).color(Color32::WHITE))
                            .fill(app_color)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(vec2(76.0, 28.0));
                        if ui.add(done_btn).clicked() {
                            app.ui.ribbon_customize_open = false;
                        }
                    });
                });
            });
        },
    );
}

/// Draw a large ribbon command button, honour its enabled state, run the command on click, and
/// attach its menu.
fn big(app: &mut SlideApp, ui: &mut Ui, icon: Icon, label: &str, id: &str, p: Value) {
    if app.ui.hidden_ribbon_items.contains(id) {
        return;
    }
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
    if app.ui.hidden_ribbon_items.contains(id) {
        return;
    }
    let en = enabled(app, id);
    let r = crate::widgets::own_tip(|| small_button(ui, icon, label, en, false)).on_hover_text(tip(id, label));
    if r.clicked() {
        run(app, id, p.clone());
    }
    crate::qat::ribbon_menu(app, &r, icon, label, id, &p);
}

fn toggle(app: &mut SlideApp, ui: &mut Ui, icon: Icon, label: &str, id: &str, on: bool) {
    if app.ui.hidden_ribbon_items.contains(id) {
        return;
    }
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

    /// The Draw tab is hidden until File › Settings › General turns it on; the others keep their order.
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
