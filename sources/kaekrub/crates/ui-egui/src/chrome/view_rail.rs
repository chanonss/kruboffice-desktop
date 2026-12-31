//! The view rail: the end slot's column of view controls (dock side, page display, rotation, fit, zoom, page
//! stepping, history and the page box) for the active document.

use craft::behavior::IconId;
use craft::behavior::kurbo::Size;
use craft::pages::PageDisplay;
use craft::theme::TypeRole;
use craft::ui::buttons::{IconButton, ToggleButton};
use craft::ui::contract::{Bind, PopupKind, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::display::Text;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::runtime::{env::Env, focus};
use craft::ui::text::{TextField, ZoomField, ZoomScale};
use egui::Ui;

use crate::PdfCraftApp;

/// Shows the rail's view cluster in its column; nothing without an active document or a current page to view, and
/// nothing while the controls sit in the bar above the document (#5240).
pub(crate) fn show(app: &mut PdfCraftApp, ui: &mut Ui) {
    // KaeKrub: the status bar holds the cluster while it shows.
    if !super::status_bar_shown(app) {
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| controls(app, ui, false, Part::All));
    }
}

/// KaeKrub: the status bar's page box, as the drafts write it: "Page [n] of N".
pub(crate) fn show_status_page(app: &mut PdfCraftApp, ui: &mut Ui) {
    controls(app, ui, true, Part::Page);
}

/// KaeKrub: the status bar's view controls at its end: the page display toggles, then zoom out, a zoom slider, zoom
/// in and the zoom field, as the drafts draw them.
pub(crate) fn show_status(app: &mut PdfCraftApp, ui: &mut Ui) {
    controls(app, ui, true, Part::View);
}

/// Which of the controls a call shows: all of them in the rail, or one end of the status bar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    All,
    Page,
    View,
}

const CONTEXT: &str = "KaeKrub ribbon";

fn controls(app: &mut PdfCraftApp, ui: &mut Ui, top: bool, part: Part) {
    let Some((index, id)) = app.active_ids() else { return };
    let Some(doc) = app.session.get(id) else { return };
    let page_count = doc.info.pages.len();
    let labels: Vec<String> = doc.info.pages.iter().map(|p| p.label.clone()).collect();
    let Some(view) = app.views.get_mut(index) else { return };
    let current = view.current();
    // Without a current page there is nothing to view or zoom.
    let Some(page) = doc.info.pages.get(current) else { return };
    let page_size = Size::new(f64::from(page.width.max(1.0)), f64::from(page.height.max(1.0)));

    let (field_size, caption_size) = {
        let env = Env::of(ui);
        // The page box takes the rail's whole width, as the zoom field does, so a four-digit page number fits.
        let width = if top { env.tokens.size.rail.button } else { ui.available_width() };
        let height = env.tokens.size.control.md;
        let (caption, body) = (env.tokens.typography.caption.size, env.tokens.typography.body.size);
        if top {
            // KaeKrub's status bar: the fields fit inside the bar, and the page box holds four digits.
            let digits = ui.fonts_mut(|f| f.layout_no_wrap("8888".into(), egui::FontId::proportional(body), egui::Color32::PLACEHOLDER).size().x);
            (egui::vec2(width.max(digits + 2.0 * env.tokens.space.pad.control), height.min(ui.available_height())), caption)
        } else {
            (egui::vec2(width, height), caption)
        }
    };
    if part == Part::View {
        status_view(view, ui, page_size, field_size);
        return;
    }
    if part == Part::Page {
        Text::new(tl_ctx!(CONTEXT, "Page")).role(TypeRole::Caption).show(ui);
    }
    // Taken once, in the pass that shows the field, also while the field is not focused.
    let reselect = std::mem::take(&mut view.page_input_reselect);
    let input_id = view.page_input_id();
    let (field_rect, _) = ui.allocate_exact_size(field_size, egui::Sense::hover());
    let page_field = TextField::new(tl!("Current page"), Bind::bound(&mut view.page_input))
        .id(input_id)
        .centred()
        .select_on_focus()
        .select_all(reselect)
        .submits();
    let edit = page_field.show_at(ui, field_rect);
    if !edit.events.is_empty() {
        view.page_input_draft = true;
    }
    if edit.submitted {
        let typed = view.page_input.clone();
        view.go_to_typed(&typed, &labels);
        view.page_input_draft = false;
    }
    if edit.escaped {
        view.page_input_draft = false;
    }
    // Navigation updates the box, never text being typed into it: the field keeps the focus after Enter, and its
    // focus is on its text part, which counts as the field.
    if !(view.page_input_draft && focus::is_focused(ui.ctx(), edit.response.id)) {
        view.page_input_draft = false;
        view.page_input = view.current_page_label(labels.get(view.current()).map(String::as_str));
    }

    let label = labels.get(current).map_or("", String::as_str);
    // Out of range (an empty document) reads "Page 0 of 0", never past the end.
    let shown = if current < page_count { current + 1 } else { page_count };
    let of = crate::i18n::fmt(crate::i18n::t("Page {p} of {n}"), &[("p", &shown.to_string()), ("n", &page_count.to_string())]);
    let position = super::page_position(current, page_count, label);
    // "1488/1500" has no space to wrap at and is wider than the rail: it breaks after the slash instead.
    let one_line =
        ui.fonts_mut(|fonts| fonts.layout_no_wrap(position.clone(), egui::FontId::proportional(caption_size), egui::Color32::PLACEHOLDER).size().x);
    if top {
        Text::new(tl_ctx!(CONTEXT, "of")).role(TypeRole::Caption).show(ui);
        Text::new(position).role(TypeRole::Caption).tooltip(of).show(ui);
        return;
    } else {
        let position = if one_line > ui.available_width() { position.replacen('/', "/\n", 1) } else { position };
        ui.vertical_centered(|ui| Text::new(position).role(TypeRole::Caption).tooltip(of).show(ui));
    }

    IconButton::command(IconId::new("tb-chevron-left"), "view.previous_view").show(ui);
    IconButton::command(IconId::new("tb-chevron-right"), "view.next_view").show(ui);
    IconButton::command(IconId::new("tb-chevron-up"), "view.previous_page").show(ui);
    IconButton::command(IconId::new("tb-chevron-down"), "view.next_page").show(ui);

    // The percent suffix and three digits need the rail's full width, not an icon button's width.
    // In a row the field takes a fixed width, not what is left.
    let zoom_width = if top { field_size.x * 1.75 } else { ui.available_width() };
    let zoom_size = egui::vec2(zoom_width, field_size.y);
    let (zoom_rect, _) = ui.allocate_exact_size(zoom_size, egui::Sense::hover());
    let field = ZoomField::new(tl!("Zoom"), view.canvas_view(), page_size).scale(ZoomScale::Points).show_at(ui, zoom_rect);
    if let Some(edited) = field.view.committed() {
        view.apply_canvas_view(edited);
    }

    IconButton::command(IconId::new("tb-zoom-in"), "view.zoom.in").show(ui);
    IconButton::command(IconId::new("tb-zoom-out"), "view.zoom.out").show(ui);
    ToggleButton::command("view.full_screen").icon(IconId::new("tb-presentation")).icon_only().show(ui);
    IconButton::command(IconId::new("tb-maximize"), "view.fit_toggle").label(crate::commands::control_label("view.fit_toggle")).show(ui);
    IconButton::command(IconId::new("tb-rotate-clockwise"), "view.rotate.cw").show(ui);

    // The rows' marks come from the commands' checked state (the catalog), not from here.
    let display_icon = if view.view.display == PageDisplay::Single { "file-text" } else { "columns-2" };
    let display = IconButton::new(IconId::new(display_icon)).label(tl!("Page display")).popup(PopupKind::Menu).show(ui);
    Menu::new(tl!("Page display")).opened_by(&display.response, Trigger::Press).show(ui, |ui, _| {
        for command in [
            "view.layout.single",
            "view.layout.two_up",
            "view.continuous",
            "view.page_gaps",
            "view.layout.cover",
            "view.fit_width_scrolling",
            "view.fit_one_page",
            "view.zoom.actual_size",
            "view.zoom.page_level",
            "view.fit_visible",
            "view.read_mode",
            "view.full_screen",
        ] {
            MenuItem::command(command).show(ui);
        }
    });

    if !top {
        // KaeKrub: one footer button swaps navigation and Tools (production docked the rail and moved the controls).
        IconButton::command(IconId::new("tb-arrows-exchange"), "view.panels.swap").show(ui);
    }
}

/// KaeKrub's status-bar view controls (`Part::View`): single page, continuous and two pages, the page display menu,
/// then zoom out, a zoom slider, zoom in and the zoom field.
fn status_view(view: &mut crate::canvas::DocView, ui: &mut Ui, page_size: Size, field_size: egui::Vec2) {
    for (icon, command, label) in [
        ("tb-file", "view.layout.single", tl_ctx!(CONTEXT, "Single page view")),
        ("tb-arrows-down", "view.continuous", tl_ctx!(CONTEXT, "Continuous view")),
        ("tb-columns-2", "view.layout.two_up", tl_ctx!(CONTEXT, "Two-page view")),
    ] {
        ToggleButton::command(command).icon(IconId::new(icon)).icon_only().label(label).show(ui);
    }
    let display = IconButton::new(IconId::new("tb-chevron-down")).label(tl!("Page display")).popup(PopupKind::Menu).show(ui);
    Menu::new(tl!("Page display")).opened_by(&display.response, Trigger::Press).show(ui, |ui, _| {
        for command in [
            "view.layout.single",
            "view.layout.two_up",
            "view.continuous",
            "view.page_gaps",
            "view.layout.cover",
            "view.fit_width_scrolling",
            "view.fit_one_page",
            "view.zoom.actual_size",
            "view.zoom.page_level",
            "view.fit_visible",
            "view.rotate.cw",
            "view.read_mode",
            "view.full_screen",
        ] {
            MenuItem::command(command).show(ui);
        }
    });
    ui.add_space(6.0);
    IconButton::command(IconId::new("tb-chevron-left"), "view.previous_view").show(ui);
    IconButton::command(IconId::new("tb-chevron-right"), "view.next_view").show(ui);
    IconButton::command(IconId::new("tb-maximize"), "view.fit_toggle").label(crate::commands::control_label("view.fit_toggle")).show(ui);
    ui.add_space(6.0);
    IconButton::command(IconId::new("tb-zoom-out"), "view.zoom.out").show(ui);
    // The slider moves the zoom between 10% and 800% on a log scale; a drag ends any fit, as a typed zoom does.
    let mut zoom = view.zoom();
    let slider = egui::Slider::new(&mut zoom, 0.1..=8.0).logarithmic(true).show_value(false);
    let response = ui.scope(|ui| {
        ui.spacing_mut().slider_width = 120.0;
        ui.add(slider)
    });
    let response = response.inner.on_hover_text(tl_ctx!(CONTEXT, "Zoom"));
    // Its accessible name, as the zoom field's: the slider draws no label of its own.
    response.widget_info(|| egui::WidgetInfo::slider(true, zoom * 100.0, tl_ctx!(CONTEXT, "Zoom slider")));
    if response.changed() && zoom.is_finite() {
        view.view.fit = craft::pages::Fit::None;
        view.view.zoom = zoom;
    }
    IconButton::command(IconId::new("tb-zoom-in"), "view.zoom.in").show(ui);
    let (zoom_rect, _) = ui.allocate_exact_size(egui::vec2(field_size.x * 1.75, field_size.y), egui::Sense::hover());
    let field = ZoomField::new(tl!("Zoom"), view.canvas_view(), page_size).scale(ZoomScale::Points).show_at(ui, zoom_rect);
    if let Some(edited) = field.view.committed() {
        view.apply_canvas_view(edited);
    }
    ToggleButton::command("view.full_screen").icon(IconId::new("tb-presentation")).icon_only().show(ui);
}
