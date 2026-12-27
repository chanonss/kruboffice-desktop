//! Title bar (Quick Access Toolbar), ribbon tabs and ribbon groups, and keyboard shortcuts.

use egui::{Align2, Color32, CornerRadius, Key, Modifiers, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use gridcraft_engine::model::{HAlign, Style, VAlign};
use serde_json::json;

use crate::SheetApp;
use crate::icons::{self, Icon};
use crate::keytips::keytip_table;
use crate::theme::{self, Cat, Tokens};
use crate::widgets::{
    big_button, big_split_button, color_palette, icon_button, small_button, small_split_button, small_toggle_button, split_button, toggle_button,
};

mod automate;
mod contextual;
mod controls;
mod data;
mod data_tools_pane;
mod format_cells_pane;
mod formulas;
mod galleries;
mod home;
mod insert;
mod page_layout;
mod review;
mod shortcuts;
mod side_panels;
mod title_bar;
mod view;

use automate::automate;
pub(crate) use contextual::corner_number;
pub(crate) use controls::{ComboResult, editable_combo};
use controls::{act, keytip};
use data::data;
use formulas::formulas;
pub use home::FONTS;
/// The style the Home tab shows, for the macOS menu bar.
#[cfg(any(target_os = "macos", test))]
pub(crate) use home::font_style as selected_style;
use home::home;
use insert::{draw, insert};
use page_layout::page_layout;
use review::review;
pub use shortcuts::shortcut;
pub use side_panels::{FORMAT_PANE, SIDE_PANES, pane_icon, pane_title, show_pane};
pub use title_bar::{MAC_CONTENT_LEFT, MAC_TITLE_BAR, TITLE_LEFT_PAD, window_frame};
/// Where the apps put the macOS traffic lights' centres (`krub_icons::chrome::MAC_LIGHTS_CENTRE_Y`).
pub const MAC_LIGHTS_CENTRE_Y: f32 = krub_icons::chrome::MAC_LIGHTS_CENTRE_Y;
use title_bar::{TITLE_BAR_H, TITLE_CONTROL_H};
use view::view;

pub const TABS: &[&str] = &["Home", "Insert", "Draw", "Page Layout", "Formulas", "Data", "Review", "View", "Automate"];
const _: () = assert!(TITLE_CONTROL_H < TITLE_BAR_H, "title-bar controls keep a margin above and below");

/// Height of the teal tab strip, which runs on from the title bar. The active tab reaches the
/// ribbon at its bottom edge.
const TAB_STRIP_H: f32 = krub_icons::chrome::TAB_STRIP_H;

/// Height of a tab's pill on the strip (RIBBON.2, as in KhianKrub).
const TAB_PILL_H: f32 = krub_icons::chrome::TAB_PILL_H;

/// Draws the ribbon tabs and the active tab's horizontally scrollable card, resetting an unavailable contextual tab to Home.
pub fn show(app: &mut SheetApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let b = t.on_band();
    let collapsed = app.ui.ribbon_collapsed;
    // The KrubOffice heights (`krub_icons::chrome`): the tab strip, and the ribbon under it.
    // The one bar (owner, 2026-11-18) holds the tabs, with room above them, then the ribbon.
    // A host that draws its own title bar (`Chrome::title_bar` off) gets the tabs alone: no room
    // above them, no file pill, user icon or Quick Access Toolbar.
    let window_bar = app.chrome.title_bar;
    let bar_h = if window_bar { krub_icons::chrome::ONE_BAR_H } else { TAB_STRIP_H };
    let gap = if window_bar { krub_icons::chrome::ONE_BAR_GAP } else { 0.0 };
    // As much room under the tabs' row as above it, so the row sits in the bar's middle; the
    // active tab reaches down through it into the ribbon.
    let foot = if window_bar { krub_icons::chrome::ONE_BAR_FOOT } else { 0.0 };
    let style = app.ui.ribbon_style;
    let bubbles = style.has_bubbles();
    let glass_top = style.full_glass();
    let body_h = if bubbles { crate::ribbon_layout::BUBBLE_RIBBON_H } else { crate::ribbon_layout::RIBBON_H };
    let h = if collapsed { bar_h } else { bar_h + body_h };
    // A contextual tab exists only while its object is selected (Excel hides Table Design once the
    // cell leaves the table); a remembered one that is gone would draw an empty ribbon.
    if CONTEXTUAL_TABS.contains(&app.ui.ribbon_tab.as_str()) && !contextual_tabs(app).contains(&app.ui.ribbon_tab.as_str()) {
        app.ui.ribbon_tab = "Home".to_string();
    }
    // The Draw tab is off by default; a keytip or a remembered tab must not show it without its tab.
    if app.ui.ribbon_tab == "Draw" && !app.ui.show_draw_tab {
        app.ui.ribbon_tab = "Home".to_string();
    }
    // The same for the Automate tab, also off by default.
    if app.ui.ribbon_tab == "Automate" && !app.ui.show_automate_tab {
        app.ui.ribbon_tab = "Home".to_string();
    }
    egui::Panel::top("ribbon")
        .exact_size(h)
        .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT).inner_margin(egui::Margin { left: 10, right: 10, top: 0, bottom: 0 }))
        .show_separator_line(false)
        .show(ui, |ui| {
            let screen = ui.ctx().content_rect();
            let top = ui.cursor().min.y;
            let band_rect = Rect::from_min_max(pos2(screen.left(), top), pos2(screen.right(), top + bar_h));
            let strip = Rect::from_min_max(pos2(screen.left(), top + gap), pos2(screen.right(), band_rect.bottom() - foot));
            let full_rect = Rect::from_min_max(pos2(screen.left(), top), pos2(screen.right(), top + h));
            let body_rect = Rect::from_min_max(pos2(screen.left(), band_rect.bottom()), pos2(screen.right(), top + h));
            if style.full_glass() {
                crate::floating::bar_glass(app, ui, full_rect);
            } else {
                paint_ribbon_bg(ui.painter(), &t, style, collapsed, [band_rect, body_rect], app.ui.glass_opacity);
            }
            // The bar's empty parts drag the window (the title bar used to).
            if window_bar {
                title_bar::window_drag(ui, band_rect);
            }

            // On macOS the tabs start after the traffic lights.
            let left_pad = if window_bar { TITLE_LEFT_PAD } else { 8.0 };
            let tabs_rect = Rect::from_min_max(pos2(screen.left() + left_pad, strip.top()), pos2(screen.right() - 8.0, strip.bottom()));
            let action_left = if window_bar {
                ui.scope_builder(egui::UiBuilder::new().max_rect(tabs_rect).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                    title_bar::bar_right(app, ui, glass_top)
                })
                .inner
            } else {
                tabs_rect.right()
            };
            // The file pill keeps at least its narrowest width after the tabs.
            let pill_room = if window_bar { krub_icons::chrome::PILL_MIN_W + 2.0 * krub_icons::chrome::PILL_MARGIN } else { 0.0 };
            let file_end = if app.chrome.file_tab {
                let file_rect = Rect::from_min_size(tabs_rect.min, vec2(72.0, 30.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(file_rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                    file_menu(app, ui, glass_top)
                })
                .inner
                    + 4.0
            } else {
                tabs_rect.left()
            };
            // The Quick Access Toolbar follows File (owner, 2026-11-18): Undo and Redo by default.
            let file_end = if window_bar {
                let qat = Rect::from_min_size(pos2(file_end, tabs_rect.top()), vec2(title_bar::quick_access_width(app) + 8.0, tabs_rect.height()));
                let drawn = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(qat).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                        title_bar::bar_quick_access(app, ui, glass_top)
                    })
                    .response
                    .rect;
                // The tabs start after what the toolbar really drew, so they never overlap it.
                qat.right().max(drawn.right()) + 4.0
            } else {
                file_end
            };
            let ctx_tabs = contextual_tabs(app);
            let tabs: Vec<_> = TABS
                .iter()
                .copied()
                .filter(|t| (*t != "Draw" || app.ui.show_draw_tab) && (*t != "Automate" || app.ui.show_automate_tab))
                .chain(ctx_tabs.iter().copied())
                .collect();
            let lang = app.ui.language;
            let show_numbers = app.ui.show_ribbon_tab_numbers;
            // Keytips are choosing a tab: the numbers on the tabs are the keys (owner, 2026-11-19).
            let choosing = app.keytips.prefix() == Some("");
            app.keytip_tabs = tabs.clone();
            let font = theme::ui_font(13.5);
            let metrics: Vec<_> = tabs
                .iter()
                .map(|tab| {
                    let width = ui.painter().layout_no_wrap(lang.tr(tab).to_string(), theme::ui_bold(13.5), b.text).size().x + 24.0;
                    let priority = if app.ui.ribbon_tab == *tab { 2 } else { u8::from(ctx_tabs.contains(tab)) };
                    (width + if show_numbers { crate::ribbon_layout::TAB_BADGE_SPACE } else { 0.0 }, priority)
                })
                .collect();
            let tab_row = Rect::from_min_size(pos2(tabs_rect.left(), strip.top()), vec2(tabs_rect.width(), TAB_STRIP_H));
            let (slots, overflow) =
                crate::ribbon_layout::tab_slots(tab_row, file_end, action_left - 4.0 - pill_room, &metrics, app.ui.ribbon_tabs_centered);
            let tabs_end = slots.iter().flatten().chain(overflow.iter()).map(|r| r.right()).fold(file_end, f32::max);
            for (index, (&tab, slot)) in tabs.iter().zip(&slots).enumerate() {
                let Some(r) = *slot else { continue };
                let active = app.ui.ribbon_tab == tab;
                let label = lang.tr(tab);
                let resp = ui.interact(r, ui.scope_id().with(("pilot_tab", tab)), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
                let color = paint_tab_pill(ui.painter(), r, active, resp.hovered(), ctx_tabs.contains(&tab), glass_top, &t, &b);
                crate::ribbon_layout::tab_label(
                    ui.painter(),
                    r,
                    label,
                    if active { theme::ui_bold(13.5) } else { font.clone() },
                    color,
                    show_numbers.then_some((index + 1, t.band_ink)),
                    choosing.then_some(b.accent),
                );
                if resp.clicked() {
                    app.ui.ribbon_tab = tab.to_string();
                    app.ui.ribbon_collapsed = active && !collapsed;
                }
                if resp.double_clicked() {
                    app.ui.ribbon_collapsed = !collapsed;
                }
                // Choosing a tab: its number is the key (gold above); a tab without a shown number
                // gets a badge with its number, or its letter past the tenth.
                if choosing && !show_numbers {
                    let badge = krub_icons::tab_keys::tab_badge(index + 1);
                    if let Some(sequence) = badge.as_deref().or(keytip_table::tab_sequence(tab)) {
                        keytip(app, ui, sequence, pos2(r.center().x, r.bottom() - 1.0));
                    }
                } else if choosing
                    && index + 1 > 10
                    && let Some(sequence) = keytip_table::tab_sequence(tab)
                {
                    keytip(app, ui, sequence, pos2(r.center().x, r.bottom() - 1.0));
                }
            }
            if let Some(rect) = overflow {
                let response = ui.interact(rect, ui.scope_id().with("more_tabs"), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lang.tr("More tabs")));
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "»", font, if glass_top { t.text } else { b.text });
                egui::Popup::menu(&response.on_hover_text(lang.tr("More tabs"))).show(|ui| {
                    for (&tab, slot) in tabs.iter().zip(slots) {
                        if slot.is_none() && ui.button(lang.tr(tab)).clicked() {
                            app.ui.ribbon_tab = tab.to_string();
                            app.ui.ribbon_collapsed = false;
                            ui.close();
                        }
                    }
                });
            }
            // The file pill, centred between the last tab and the right end.
            if window_bar {
                title_bar::file_pill(app, ui, krub_icons::chrome::pill_area(strip, tabs_end, action_left - 8.0), glass_top);
            }
            if collapsed {
                return;
            }
            // Anchor the content to KhianKrub's 8 px window margin, independently of the tabs'
            // frame padding. Keep it within the window even when the tab row is wider.
            let screen = ui.ctx().content_rect();
            let margin = crate::ribbon_layout::CONTENT_MARGIN;
            let customize_w = 28.0;
            let card = Rect::from_min_size(
                pos2(screen.left() + margin, band_rect.bottom()),
                vec2((screen.width() - 2.0 * margin - customize_w).max(0.0), body_h),
            );
            let mut inner = if bubbles { card } else { card.shrink2(vec2(0.0, crate::ribbon_layout::RIBBON_PAD)) };
            // The middle of the line of buttons: the room under it is not the room above it.
            let row_y =
                if bubbles { card.top() + crate::ribbon_layout::BUBBLE_RIBBON_PAD + crate::ribbon_layout::CONTENT_H / 2.0 } else { card.center().y };
            // The arrows of a ribbon wider than its window stand beside the line, not over it.
            let cue = krub_icons::chrome::SCROLL_CUE_W;
            inner.max.x = (inner.max.x - cue).max(inner.min.x);
            if ui.ctx().data(|d| d.get_temp::<bool>(RibbonOverflow::scrolled_id(&app.ui.ribbon_tab))).unwrap_or(false) {
                inner.min.x = (inner.min.x + cue).min(inner.max.x);
            }
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(inner).ui_stack_info(egui::UiStackInfo::default().with_tag(crate::ribbon_layout::RIBBON_COMMANDS)),
                |ui| {
                    // One scroll state per tab: a tab opened after scrolling another starts at its
                    // left edge, and a tab keeps its own offset while others are used.
                    let tab = app.ui.ribbon_tab.clone();
                    // SIZEGUARD.1: a line wider than the window scrolls with the mouse wheel as
                    // well as the edge arrows; keep the floating scrollbar hidden so hovering the
                    // bottom of the ribbon does not expand a dark bar over the toolbar.
                    ui.style_mut().always_scroll_the_only_direction = true;
                    let mut area = egui::ScrollArea::horizontal()
                        .id_salt(("ribbon_scroll", tab.as_str()))
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                    // egui 0.37 keeps `ScrollArea`'s offset private; `scroll_offset` is the supported
                    // way to move it. An arrow click records the requested offset for the next frame.
                    // Expire it if this tab stops rendering, rather than replaying it much later.
                    if let Some((frame, x)) = ui.ctx().data_mut(|d| d.remove_temp::<(u64, f32)>(RibbonOverflow::scroll_target_id(tab.as_str())))
                        && ui.ctx().cumulative_frame_nr().saturating_sub(frame) <= 1
                    {
                        area = area.horizontal_scroll_offset(x);
                    }
                    let scroll = area.show(ui, |ui| {
                        let mut draw_row = |ui: &mut Ui| {
                            let interact = ui.spacing().interact_size.y;
                            ui.spacing_mut().interact_size.y = crate::widgets::CONTENT_H;
                            let _row = ui.horizontal(|ui| {
                                ui.spacing_mut().interact_size.y = crate::widgets::SMALL_H;
                                ui.set_min_height(crate::widgets::CONTENT_H);
                                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                                if bubbles {
                                    crate::ribbon_layout::begin_capsules(ui, t.dark);
                                }
                                let ctx = ui.ctx().clone();
                                let colour = !t.flat_icons;
                                krub_icons::tabler_colour::with_colour(&ctx, colour, || match app.ui.ribbon_tab.as_str() {
                                    "Home" => home(app, ui),
                                    "Insert" => insert(app, ui),
                                    "Draw" => draw(app, ui),
                                    "Page Layout" => page_layout(app, ui),
                                    "Formulas" => formulas(app, ui),
                                    "Data" => data(app, ui),
                                    "Review" => review(app, ui),
                                    "View" => view(app, ui),
                                    "Automate" => automate(app, ui),
                                    crate::paper_view::TAB => crate::paper_view::ribbon_tab(app, ui),
                                    _ => home(app, ui),
                                });
                                if bubbles {
                                    crate::ribbon_layout::end_capsules(ui);
                                }
                            });
                            ui.spacing_mut().interact_size.y = interact;
                            #[cfg(test)]
                            if _row.response.rect.height() > crate::widgets::CONTENT_H + 0.5 {
                                crate::ribbon_layout::TALL_GROUPS
                                    .with(|g| g.borrow_mut().push(format!("whole tab: {:.1}", _row.response.rect.height())));
                            }
                        };
                        if bubbles {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add_space(crate::ribbon_layout::BUBBLE_RIBBON_PAD);
                                draw_row(ui);
                                ui.add_space(crate::ribbon_layout::BUBBLE_RIBBON_PAD_BELOW);
                            });
                        } else {
                            draw_row(ui);
                        }
                    });
                    scroll_arrows(ui, &t, tab.as_str(), row_y, scroll);
                },
            );
            // Small customize button at the right end of the ribbon bar.
            let gear_rect = Rect::from_center_size(pos2(screen.right() - margin - customize_w * 0.5, row_y), vec2(24.0, 24.0));
            let customize_id = egui::Id::unique("ribbon_customize_open");
            let mut customize_open = ui.ctx().data(|d| d.get_temp::<bool>(customize_id)).unwrap_or(false);
            let gear_resp = ui.interact(gear_rect, ui.scope_id().with("ribbon_customize_btn"), Sense::click());
            let gear_tip = if app.ui.language == crate::i18n::Language::Th {
                "ปรับแต่งแถบเครื่องมือ..."
            } else {
                "Customize Toolbar…"
            };
            gear_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, gear_tip));
            if customize_open || gear_resp.hovered() {
                let bg = if customize_open { if t.dark { theme::BAND_TEAL } else { t.band } } else { t.hover };
                ui.painter().rect_filled(gear_rect, 12.0, bg);
            }
            let gear_fg = if customize_open { Color32::WHITE } else { t.text_dim };
            ui.painter().text(gear_rect.center(), Align2::CENTER_CENTER, "⚙", theme::ui_font(14.0), gear_fg);
            if gear_resp.on_hover_text(gear_tip).clicked() {
                customize_open = !customize_open;
                ui.ctx().data_mut(|d| d.insert_temp(customize_id, customize_open));
            }
            if customize_open {
                show_customize_sheet(app, ui.ctx(), &t, top + h + 8.0, customize_id);
            }
        });
}

/// Returns the representative toolbar items for a given ribbon tab.
fn tab_items(tab: &str) -> &'static [&'static str] {
    match tab {
        "Home" => &[
            "Paste",
            "Cut",
            "Copy",
            "Format Painter",
            "Font",
            "Font Size",
            "Bold",
            "Italic",
            "Underline",
            "Borders",
            "Fill Color",
            "Font Color",
            "Align Left",
            "Center",
            "Align Right",
            "Wrap Text",
            "Merge & Center",
            "Number Format",
            "Conditional Formatting",
            "Format as Table",
            "Insert",
            "Delete",
            "Format",
            "AutoSum",
            "Sort & Filter",
            "Find & Select",
        ],
        "Insert" => &[
            "PivotTable",
            "Table",
            "Pictures",
            "Shapes",
            "Charts",
            "Sparklines",
            "Slicer",
            "Link",
            "Comment",
            "Text Box",
            "Header & Footer",
            "Symbol",
        ],
        "Draw" => &["Select", "Draw", "Highlighter", "Eraser", "Ink Color", "Thickness"],
        "Page Layout" => {
            &["Themes", "Margins", "Orientation", "Size", "Print Area", "Breaks", "Print Titles", "Scale to Fit", "Gridlines", "Headings"]
        }
        "Formulas" => &[
            "Insert Function",
            "AutoSum",
            "Recently Used",
            "Financial",
            "Logical",
            "Text",
            "Date & Time",
            "Lookup & Reference",
            "Math & Trig",
            "Name Manager",
            "Trace Precedents",
            "Show Formulas",
            "Calculate Now",
        ],
        "Data" => &[
            "Sort",
            "Filter",
            "Text to Columns",
            "Flash Fill",
            "Remove Duplicates",
            "Data Validation",
            "Consolidate",
            "What-If Analysis",
            "Group",
            "Ungroup",
            "Subtotal",
        ],
        "Review" => {
            &["Spelling", "Statistics", "New Comment", "Delete Comment", "Previous", "Next", "Show Comments", "Protect Sheet", "Protect Workbook"]
        }
        "View" => &["Normal", "Page Break Preview", "Page Layout", "Gridlines", "Formula Bar", "Headings", "Zoom", "100%", "Freeze Panes", "Split"],
        "Automate" => &["Record Actions", "Run Script", "Manage Scripts"],
        _ => &["Paste", "Cut", "Copy", "Bold", "Italic", "AutoSum", "Sort & Filter"],
    }
}

/// Centered translucent macOS-style sheet for customizing the toolbar.
fn show_customize_sheet(app: &mut SheetApp, ctx: &egui::Context, t: &Tokens, anchor_y: f32, open_id: egui::Id) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        ctx.data_mut(|d| d.insert_temp(open_id, false));
        return;
    }
    let screen = ctx.content_rect();
    let sheet_w = 760.0_f32.min((screen.width() - 32.0).max(320.0));
    let x = screen.center().x - sheet_w * 0.5;
    let is_th = app.ui.language == crate::i18n::Language::Th;
    let lang = app.ui.language;
    let fill = if t.dark { Color32::from_rgba_unmultiplied(30, 35, 48, 242) } else { Color32::from_rgba_unmultiplied(248, 250, 253, 244) };
    let stroke = if t.dark {
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 36))
    } else {
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(15, 23, 42, 26))
    };
    let shadow =
        egui::epaint::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_rgba_unmultiplied(0, 0, 0, if t.dark { 120 } else { 42 }) };
    let frame = egui::Frame::NONE
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(14))
        .shadow(shadow)
        .inner_margin(egui::Margin::symmetric(20, 16));

    egui::Area::new(egui::Id::unique("ribbon_customize_sheet")).order(egui::Order::Foreground).fixed_pos(pos2(x, anchor_y)).show(ctx, |ui| {
        ui.set_width(sheet_w);
        frame.show(ui, |ui| {
            ui.set_width(sheet_w - 40.0);
            let header = if is_th {
                "ลากปุ่มที่ต้องการขึ้นไปวางบนแถบเครื่องมือ..."
            } else {
                "Drag your favorite items into the toolbar…"
            };
            ui.label(egui::RichText::new(header).font(theme::ui_bold(14.5)).color(t.text));
            ui.add_space(4.0);
            let tab_title = format!("{} — {}", lang.tr(app.ui.ribbon_tab.as_str()), lang.tr(app.ui.ribbon_style.label()));
            ui.label(egui::RichText::new(tab_title).font(theme::ui_font(12.0)).color(t.text_dim));
            ui.add_space(12.0);

            let chip_fill =
                if t.dark { Color32::from_rgba_unmultiplied(46, 53, 70, 220) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 230) };
            let chip_stroke = if t.dark {
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28))
            } else {
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(15, 23, 42, 20))
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for &item in tab_items(app.ui.ribbon_tab.as_str()) {
                    let label = lang.tr(item);
                    egui::Frame::NONE
                        .fill(chip_fill)
                        .stroke(chip_stroke)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(label).font(theme::ui_font(12.5)).color(t.text));
                        });
                }
            });

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                let reset_label = if is_th { "รีเซ็ต" } else { "Reset" };
                if ui.button(reset_label).clicked() {
                    app.ui.ribbon_style = theme::RibbonStyle::default();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let done_label = if is_th { "เสร็จสิ้น" } else { "Done" };
                    let app_color = if t.dark { theme::BAND_TEAL } else { t.band };
                    let done_btn = egui::Button::new(egui::RichText::new(done_label).font(theme::ui_bold(13.0)).color(Color32::WHITE))
                        .fill(app_color)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(vec2(76.0, 28.0));
                    if ui.add(done_btn).clicked() {
                        ctx.data_mut(|d| d.insert_temp(open_id, false));
                    }
                });
            });
        });
    });
}

/// Paints the ribbon's top band and body backdrop for a docked [`theme::RibbonStyle`].
fn paint_ribbon_bg(
    painter: &egui::Painter,
    t: &Tokens,
    style: theme::RibbonStyle,
    collapsed: bool,
    [band_rect, body_rect]: [Rect; 2],
    glass_opacity: f32,
) {
    painter.rect_filled(band_rect, CornerRadius::ZERO, t.band);
    if !collapsed {
        if style.has_bubbles() {
            crate::glass::paint_glass_veil(painter, body_rect, t.dark, t.window, glass_opacity);
        } else {
            crate::glass::paint_glass_strip(painter, body_rect, t.dark, t.ribbon);
        }
    }
}

/// Paints a single tab's pill background and returns its label colour.
#[allow(clippy::too_many_arguments)]
fn paint_tab_pill(
    painter: &egui::Painter,
    r: Rect,
    active: bool,
    hovered: bool,
    contextual: bool,
    glass_top: bool,
    t: &Tokens,
    b: &Tokens,
) -> Color32 {
    let pill = Rect::from_center_size(r.center(), vec2(r.width(), TAB_PILL_H));
    let radius = TAB_PILL_H / 2.0;
    if glass_top {
        if active {
            let fill = if t.dark { theme::BAND_TEAL } else { t.band };
            let rim = Color32::from_rgba_unmultiplied(255, 255, 255, 48);
            painter.rect_filled(pill, radius, fill);
            painter.rect_stroke(pill, radius, Stroke::new(1.0, rim), StrokeKind::Inside);
        } else if hovered {
            let fill = if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 20) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 14) };
            painter.rect_filled(pill, radius, fill);
        }
        return if active {
            Color32::WHITE
        } else if contextual {
            if t.dark { b.accent } else { t.accent_dark }
        } else {
            t.text
        };
    }
    if active {
        painter.rect_filled(pill, radius, t.ribbon);
    } else if hovered {
        painter.rect_filled(pill, radius, b.hover);
    }
    if active {
        if t.dark { t.text } else { t.band_ink }
    } else if contextual {
        b.accent
    } else {
        b.text
    }
}

/// How much of the active tab's groups the ribbon card shows, recorded each frame for the scroll
/// arrows and for tests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RibbonOverflow {
    /// Width of all the tab's groups.
    pub content: f32,
    /// Width of the card's content area.
    pub visible: f32,
    /// How far the groups are scrolled.
    pub offset: f32,
    /// Height of the tallest group (a column of small buttons) and of the content area.
    pub content_height: f32,
    pub visible_height: f32,
}

impl RibbonOverflow {
    /// Returns the stable id for the ribbon overflow state.
    fn id() -> egui::Id {
        egui::Id::unique("ribbon_overflow")
    }

    /// Where an arrow click asks the next frame's `ScrollArea` to scroll to.
    fn scroll_target_id(tab: &str) -> egui::Id {
        egui::Id::unique(("ribbon_scroll_target", tab))
    }

    /// Whether the tab was scrolled from its left end in the last frame: its left arrow needs room.
    fn scrolled_id(tab: &str) -> egui::Id {
        egui::Id::unique(("ribbon_scrolled", tab))
    }

    /// Last frame's overflow.
    pub fn get(ctx: &egui::Context) -> RibbonOverflow {
        ctx.data(|d| d.get_temp(Self::id())).unwrap_or_default()
    }

    /// Whether the groups are wider than the card.
    pub fn overflows(&self) -> bool {
        self.content > self.visible + 0.5
    }
}

/// When the tab's groups are wider than the card, arrows at its edges scroll them (horizontal wheel or
/// trackpad input over the card still does too). They stand level with the buttons, at `row_y`.
fn scroll_arrows(ui: &mut Ui, t: &Tokens, tab: &str, row_y: f32, scroll: egui::scroll_area::ScrollAreaOutput<()>) {
    let inner = scroll.inner_rect;
    let max = (scroll.content_size.x - inner.width()).max(0.0);
    let overflow = RibbonOverflow {
        content: scroll.content_size.x,
        visible: inner.width(),
        offset: scroll.state.clamped_offset().x,
        content_height: scroll.content_size.y,
        visible_height: inner.height(),
    };
    ui.ctx().data_mut(|d| {
        d.insert_temp(RibbonOverflow::id(), overflow);
        d.insert_temp(RibbonOverflow::scrolled_id(tab), overflow.offset > 0.5);
    });
    if !overflow.overflows() {
        return;
    }
    let step = (inner.width() * 0.6).max(60.0);
    let cue = krub_icons::chrome::SCROLL_CUE_W;
    let line = Rect::from_center_size(pos2(inner.center().x, row_y), vec2(inner.width(), krub_icons::chrome::LINE_H.min(inner.height())));
    let mut target = None;
    for (left, show) in [(true, overflow.offset > 0.5), (false, overflow.offset < max - 0.5)] {
        if !show {
            continue;
        }
        let r = if left {
            Rect::from_min_max(pos2(line.left() - cue, line.top()), line.left_bottom())
        } else {
            Rect::from_min_max(line.right_top(), pos2(line.right() + cue, line.bottom()))
        };
        let resp = ui.interact(r, ui.scope_id().with(("ribbon_scroll_arrow", left)), Sense::click());
        krub_icons::chrome::scroll_cue(ui.painter(), r, left, if resp.hovered() { t.text } else { t.text_dim });
        let name = if left { "Scroll ribbon left" } else { "Scroll ribbon right" };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if resp.on_hover_text(crate::i18n::current(ui.ctx()).tr(name)).clicked() {
            target = Some(if left { overflow.offset - step } else { overflow.offset + step });
        }
    }
    if let Some(x) = target {
        let frame = ui.ctx().cumulative_frame_nr();
        ui.ctx().data_mut(|d| d.insert_temp(RibbonOverflow::scroll_target_id(tab), (frame, x.clamp(0.0, max))));
        ui.ctx().request_repaint();
    }
}

/// The File button, and the menu it drops (`backstage::menu`).
fn file_menu(app: &mut SheetApp, ui: &mut Ui, glass_top: bool) -> f32 {
    let tok = Tokens::get(ui.ctx());
    let b = if glass_top { tok } else { tok.on_band() };
    let name = app.ui.language.tr("File");
    let font = theme::ui_font(13.5);
    let tw = ui.painter().layout_no_wrap(name.to_string(), font.clone(), b.text).size().x;
    let (r, file) = ui.allocate_exact_size(vec2((tw + 22.0).max(46.0), 30.0), Sense::click());
    file.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if file.hovered() {
        let hover_bg = if glass_top {
            if tok.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 20) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 14) }
        } else {
            b.hover
        };
        ui.painter().rect_filled(r.shrink2(vec2(2.0, 4.0)), 5.0, hover_bg);
    }
    ui.painter().text(r.center(), Align2::CENTER_CENTER, name, font, b.text);
    crate::backstage::menu(app, &file);
    if app.keytips.prefix() == Some("")
        && let Some(sequence) = keytip_table::tab_sequence("File")
    {
        keytip(app, ui, sequence, pos2(file.rect.center().x, file.rect.bottom() - 1.0));
    }
    r.right()
}

/// System / Light / Dark, as in the View tab's Display theme box (`view.theme`).
fn theme_choices(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    let mode = app.ui.theme_mode();
    for (value, label) in [("system", "System"), ("light", "Light"), ("dark", "Dark")] {
        if ui.radio(mode == value, lang.tr(label)).clicked() {
            act(app, "view.theme", json!({"mode": value}));
            ui.close();
        }
    }
}

const CONTEXTUAL_TABS: [&str; 5] = ["Table Design", "Chart Design", "Picture Format", "Shape Format", crate::paper_view::TAB];

/// The object panes the selection asks for, in the dock strip's order: what used to be the Table
/// Design, Chart Design, Picture Format and Shape Format tabs (owner, 2026-11-16).
pub fn object_panes(app: &SheetApp) -> Vec<&'static str> {
    let mut v = Vec::new();
    if let Some(d) = app.session.active()
        && let Some(sh) = d.wb.active()
    {
        if sh.table_at(d.selection.active).is_some() {
            v.push("table");
        }
        if app.selected_object.is_none() && crate::pivot_pane::active_pivot(app).is_some() {
            v.push("pivot");
        }
        if app.selected_chart().is_some_and(|id| sh.charts.iter().any(|c| c.id == id)) {
            v.push("chart");
        }
        match app.selected_object.filter(|o| sh.object_anchor(*o).is_some()).map(|o| o.kind) {
            Some(gridcraft_engine::model::ObjKind::Image) => v.push("picture"),
            Some(gridcraft_engine::model::ObjKind::Shape) => v.push("shape"),
            _ => {}
        }
    }
    v
}

/// Size, Arrange, Lock and With the cells for the selected chart, in its pane's Chart sub-panel.
pub(crate) fn object_format_pane(app: &mut SheetApp, ui: &mut Ui) {
    contextual::object_pane(app, ui);
}

/// The colour of the selection's fill, for the ring in its menu (`None`: no fill).
fn fill_now(app: &SheetApp) -> Option<Color32> {
    one_colour(app, |st| shown_color(app, &st.fill.fg))
}

/// The colour of the selection's text, for the ring in its menu (`None`: automatic).
fn font_color_now(app: &SheetApp) -> Option<Color32> {
    one_colour(app, |st| shown_color(app, &st.font.color))
}

/// At most this many cells are asked whether they have the same colour; for more, the active
/// cell's is taken, as the other buttons do.
const MAX_ASKED: u64 = 10_000;

/// The colour `of` the selected cells' styles (or of the selected text box); `None` when they differ.
fn one_colour(app: &SheetApp, of: impl Fn(&gridcraft_engine::model::Style) -> Option<Color32>) -> Option<Color32> {
    let first = of(&home::font_style(app));
    let Some(d) = app.session.active().filter(|_| app.selected_object.is_none()) else { return first };
    let Some(sh) = d.wb.active() else { return first };
    let cells = d.selection.ranges.iter().fold(0u64, |n, r| n.saturating_add(r.count()));
    if cells > MAX_ASKED {
        return first;
    }
    let mut ids: Vec<_> = d.selection.ranges.iter().flat_map(|r| r.iter()).map(|c| sh.style_id(c)).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter().all(|id| of(d.wb.styles.get(id)) == first).then_some(first)?
}

/// How a colour of the workbook shows; `None` for no colour or the automatic one.
pub(crate) fn shown_color(app: &SheetApp, color: &gridcraft_engine::model::Color) -> Option<Color32> {
    color.resolve(&app.session.active()?.wb.theme).map(theme::color32)
}

/// The workbook's theme colours, for a colour menu.
pub(crate) fn theme_colors_for(app: &SheetApp) -> [u32; 12] {
    controls::theme_colors(app)
}

/// An object pane's commands: the former contextual tab's controls, wrapped to the pane's width,
/// with a heading for each group.
pub fn object_pane(app: &mut SheetApp, ui: &mut Ui, id: &str) {
    // A selected object's Lock (owner, 2026-11-23): while it is locked, a gold line with Unlock on
    // top and the rest of the pane greyed by the pane itself, so that its Lock button, under Arrange
    // ([`contextual::object_pane`]), stays live.
    let lock = matches!(id, "chart" | "picture" | "shape")
        .then_some(app.selected_object)
        .flatten()
        .and_then(|o| Some((o, app.session.active()?.wb.active()?.object_anchor(o)?.locked)));
    if let Some((o, true)) = lock {
        let lang = crate::i18n::current(ui.ctx());
        if krub_icons::object_lock::pane_banner(ui, lang.tr("Locked: it can't be moved, resized or edited."), lang.tr("Unlock")) {
            app.run_or_alert("shape.lock", json!({"kind": o.kind.name(), "id": o.id, "locked": false}));
        }
    }
    object_pane_body(app, ui, id);
}

/// The selected object's Lock, gold while it is locked, across the pane.
fn lock_button(app: &mut SheetApp, ui: &mut Ui) {
    let Some(o) = app.selected_object else { return };
    let Some(locked) = app.session.active().and_then(|d| Some(d.wb.active()?.object_anchor(o)?.locked)) else { return };
    let lang = crate::i18n::current(ui.ctx());
    let w = ui.available_width().floor();
    if krub_icons::object_lock::lock_tile(ui, locked, lang.tr("Lock"), lang.tr("Lock it so it can't be moved, resized or edited"), w).clicked() {
        app.run_or_alert("shape.lock", json!({"kind": o.kind.name(), "id": o.id}));
    }
}

fn object_pane_body(app: &mut SheetApp, ui: &mut Ui, id: &str) {
    // The chart pane shared by the three apps (owner, 2026-11-19).
    if id == "chart" {
        crate::chart_pane::show(app, ui);
        return;
    }
    if id == "pivot" {
        crate::pivot_pane::show(app, ui);
        return;
    }
    if id == "table" {
        crate::widgets::in_pane(|| contextual::table_pane(app, ui));
        return;
    }
    // A picture's and a shape's pane: the layout shared by the three apps.
    crate::widgets::in_pane(|| contextual::object_pane(app, ui));
}

fn contextual_tabs(app: &SheetApp) -> Vec<&'static str> {
    // A table's, chart's, picture's and shape's commands are in the right-hand pane
    // ([`object_panes`]), not in contextual tabs.
    let mut v = Vec::new();
    if app.session.active().is_some_and(|d| d.wb.active().is_some()) && app.grid.hf_edit.is_some() {
        v.push(crate::paper_view::TAB);
    }
    v
}

#[cfg(test)]
mod fit_tests;
#[cfg(test)]
mod one_button_tests;
#[cfg(test)]
mod side_panel_tests;
#[cfg(test)]
mod table_pane_tests;

#[cfg(test)]
mod tooltip_tests {
    /// A ribbon tooltip names its control only; `widgets::tooltip_shortcut` adds the shortcut of
    /// the platform it runs on. A Command-key glyph written into the text would show on Windows
    /// and Linux, where the shortcut is a Ctrl or Alt one (AutoSum is Alt+=).
    #[test]
    fn tooltips_leave_the_shortcut_to_the_platform_lookup() {
        let sources = [
            include_str!("ribbon.rs"),
            include_str!("ribbon/automate.rs"),
            include_str!("ribbon/contextual.rs"),
            include_str!("ribbon/controls.rs"),
            include_str!("ribbon/data.rs"),
            include_str!("ribbon/formulas.rs"),
            include_str!("ribbon/galleries.rs"),
            include_str!("ribbon/home.rs"),
            include_str!("ribbon/insert.rs"),
            include_str!("ribbon/page_layout.rs"),
            include_str!("ribbon/review.rs"),
            include_str!("ribbon/shortcuts.rs"),
            include_str!("ribbon/title_bar.rs"),
            include_str!("ribbon/view.rs"),
        ];
        let mac_only = sources.iter().flat_map(|s| s.lines()).filter(|l| l.contains('\u{2318}')).collect::<Vec<_>>();
        assert!(mac_only.is_empty(), "Command-key glyph in ribbon text: {mac_only:?}");
    }
}
