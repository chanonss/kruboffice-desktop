//! The web start screen (nothing open yet): a top bar (PhutKrub, Open file, Options, the KrubOffice
//! apps), a greeting, the themes (each with its starter deck, if it has one, as a link under it), then
//! the drafts kept in this browser. Choosing a tile, link or draft opens it in a new tab (`./?theme=…`, `./?template=…`, `./?draft=…`), so this
//! page stays where it is.

use super::files::tile;
use super::{Align2, Color32, CornerRadius, Icon, Rect, RichText, Sense, SlideApp, Stroke, Tokens, Ui, icons, json, pos2, theme, vec2};
use crate::DraftAction;

/// `text` as a URL query value: letters, digits and `-_.~` stay, every other byte becomes `%XX`.
pub(crate) fn url_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Open `./?{key}={value}` in a new tab.
fn open_in_new_tab(ui: &Ui, key: &str, value: &str) {
    let url = if value.is_empty() { format!("./?{key}") } else { format!("./?{key}={}", url_component(value)) };
    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
}

/// A button with a drawn icon before its text.
fn icon_text_button(ui: &mut Ui, icon: Icon, text: &str) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let font = theme::font(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, t.text);
    let size = vec2(10.0 + 16.0 + 6.0 + galley.size().x + 10.0, 30.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let fill = if resp.is_pointer_button_down_on() {
        t.pressed
    } else if resp.hovered() {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect(r, CornerRadius::same(5), fill, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(16.0, 16.0)), icon, t.text, false);
    ui.painter().galley(pos2(r.min.x + 32.0, r.center().y - galley.size().y / 2.0), galley, t.text);
    resp
}

/// "Google Drive" with the shared cloud icon: opens File › Open, where Drive is.
fn cloud_button(ui: &mut Ui) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let galley = ui.painter().layout_no_wrap("Google Drive".to_string(), theme::font(13.0), t.text);
    let size = vec2(10.0 + 16.0 + 6.0 + galley.size().x + 10.0, 30.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Google Drive"));
    let fill = if resp.hovered() { t.hover } else { Color32::TRANSPARENT };
    ui.painter().rect(r, CornerRadius::same(5), fill, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    krub_icons::paint_named(
        ui.painter(),
        Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(16.0, 16.0)),
        "cloud",
        t.text,
        false,
        false,
    );
    ui.painter().galley(pos2(r.min.x + 32.0, r.center().y - galley.size().y / 2.0), galley, t.text);
    resp
}

pub(crate) fn web_home(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::top("web_home_bar")
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(t.card).inner_margin(egui::Margin::symmetric(20, 10)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                // The app's logo, the same as its app icon.
                krub_icons::logo::paint(ui.painter(), r, krub_icons::logo::App::PhutKrub, 1.0);
                ui.add_space(4.0);
                // The name gives way to the buttons on narrow screens (an iPad in portrait).
                if ui.available_width() > 560.0 {
                    ui.label(RichText::new(tl!("PhutKrub")).font(theme::bold(17.0)).color(t.text));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    app_switcher(ui);
                    if icon_text_button(ui, Icon::Settings, tl!("Options")).clicked() {
                        app.open_backstage(crate::backstage::Page::Options);
                    }
                    if app.services.google_drive.is_some() && cloud_button(ui).clicked() {
                        app.open_backstage(super::Page::Open);
                    }
                    if icon_text_button(ui, Icon::OpenFolder, tl!("Open file")).clicked() {
                        let _ = app.run("app.openDialog", json!({}));
                    }
                });
            });
        });
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.canvas)).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // A centred column on wide windows.
            let width = ui.available_width().min(1000.0);
            let side = ((ui.available_width() - width) / 2.0).max(0.0) + 24.0;
            ui.add_space(28.0);
            ui.horizontal_top(|ui| {
                ui.add_space(side);
                ui.vertical(|ui| {
                    ui.set_max_width(width - 48.0);
                    ui.label(RichText::new(tl!("Hello! What would you like to present?")).font(theme::bold(24.0)).color(t.text));
                    ui.label(RichText::new(tl!("Pick a theme, or pick up a draft where you left off.")).font(theme::font(13.5)).color(t.text_dim));
                    ui.add_space(18.0);
                    theme_tiles(ui);
                    ui.add_space(28.0);
                    drive_list(app, ui);
                    drafts_list(app, ui);
                    ui.add_space(28.0);
                });
            });
        });
    });
}

/// Blank and the built-in themes, one card each; each opens in a new tab. A theme with a starter deck
/// (and Blank, whose theme the sample deck uses) has a small link under its card that opens the same
/// theme with example slides, so a theme never shows up twice on this page.
fn theme_tiles(ui: &mut Ui) {
    let starters = deckcraft_engine::templates::matching("");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        let sample =
            (tl!("Example slides: Northern Lights").to_string(), crate::i18n::fmtp(tl!("{} slides"), &[&deckcraft_engine::sample::SLIDE_COUNT]));
        let (card, link) = theme_card(ui, tl!("Blank Presentation"), None, Some(&sample));
        if card {
            open_in_new_tab(ui, "new", "blank");
        }
        if link {
            open_in_new_tab(ui, "sample", "");
        }
        // The default theme is already offered as Blank Presentation.
        for th in deckcraft_model::theme::builtin_themes().iter().filter(|th| th.name != "DeckCraft") {
            let starter = starters.iter().find(|st| st.theme == th.name);
            let extra = starter.map(|st| {
                (
                    crate::i18n::fmtp(tl!("Example slides: {}"), &[&st.name]),
                    crate::i18n::fmtp(tl!("{} slides"), &[&st.slides.len()]) + " · " + st.summary,
                )
            });
            let (card, link) = theme_card(ui, &th.name, Some(th), extra.as_ref());
            if card {
                open_in_new_tab(ui, "theme", &th.name);
            }
            if link && let Some(st) = starter {
                open_in_new_tab(ui, "template", st.name);
            }
        }
    });
}

/// A theme tile with, when `example` is given, a link under it (its text and hover text); the same
/// height either way, so the rows line up. Returns (card clicked, link clicked).
fn theme_card(ui: &mut Ui, label: &str, th: Option<&deckcraft_model::Theme>, example: Option<&(String, String)>) -> (bool, bool) {
    let mut out = (false, false);
    // A fixed size up front (the tile is 176 × 134), so `horizontal_wrapped` knows when to wrap.
    let w = 176.0;
    let size = vec2(w, 134.0 + 20.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        out.0 = tile(ui, label, th).clicked();
        ui.allocate_ui_with_layout(vec2(w, 20.0), egui::Layout::top_down(egui::Align::Center), |ui| {
            ui.set_min_size(vec2(w, 20.0));
            if let Some((text, hover)) = example {
                let t = Tokens::get(ui.ctx());
                let link = egui::Label::new(RichText::new(format!("+ {text}")).font(theme::font(11.5)).color(t.accent)).sense(Sense::click());
                let resp = ui.add(link).on_hover_text(hover.as_str()).on_hover_cursor(egui::CursorIcon::PointingHand);
                out.1 = resp.clicked();
            }
        });
    });
    out
}

/// The suite's app switcher in the top bar: a 3 x 3 dot button that opens a menu of the KrubOffice
/// apps (this one marked, the coming one faded) and a link to kruboffice.app.
fn app_switcher(ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("KrubOffice apps")));
    let resp = resp.on_hover_text(tl!("KrubOffice apps"));
    if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, t.hover);
    }
    for (dx, dy) in (0..9).map(|i| ((i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0)) {
        ui.painter().circle_filled(pos2(r.center().x + dx * 6.0, r.center().y + dy * 6.0), 1.8, t.text);
    }
    egui::Popup::menu(&resp).align(egui::RectAlign::BOTTOM_END).show(|ui| {
        ui.set_min_width(268.0);
        ui.label(RichText::new("KrubOffice").font(theme::font(11.5)).color(t.text_dim));
        use krub_icons::logo::App;
        if app_switcher_row(ui, App::KhianKrub, tl!("KhianKrub"), tl!("Documents"), None, true) {
            ui.ctx().open_url(egui::OpenUrl::new_tab("https://khiankrub.app/"));
            ui.close();
        }
        if app_switcher_row(ui, App::KhitKrub, tl!("KhitKrub"), tl!("Spreadsheets"), None, true) {
            ui.ctx().open_url(egui::OpenUrl::new_tab("https://khitkrub.app/"));
            ui.close();
        }
        app_switcher_row(ui, App::PhutKrub, tl!("PhutKrub"), tl!("Presentations"), Some(tl!("Here")), false);
        ui.separator();
        if ui.button(tl!("See all apps at kruboffice.app")).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab("https://kruboffice.app/"));
            ui.close();
        }
    });
}

/// One app in the switcher: its logo, name and kind.
/// `badge` marks the app you are in; an app that isn't there yet (not `live`, no badge) draws
/// faded. True when a live app other than this one is clicked.
fn app_switcher_row(ui: &mut Ui, logo: krub_icons::logo::App, name: &str, kind: &str, badge: Option<&str>, live: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let faded = badge.is_none() && !live;
    let fade = if faded { 0.45 } else { 1.0 };
    let sense = if live { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(268.0), 44.0), sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}, {kind}")));
    if badge.is_some() || resp.hovered() {
        ui.painter().rect_filled(r, 8.0, t.hover);
    }
    let tile_rect = Rect::from_min_size(pos2(r.min.x + 6.0, r.min.y + 7.0), vec2(30.0, 30.0));
    krub_icons::logo::paint(ui.painter(), tile_rect, logo, fade);
    let x = tile_rect.max.x + 10.0;
    let name_color = if faded { t.text_dim } else { t.text };
    ui.painter().text(pos2(x, r.min.y + 15.0), Align2::LEFT_CENTER, name, theme::font(13.5), name_color);
    ui.painter().text(pos2(x, r.min.y + 31.0), Align2::LEFT_CENTER, kind, theme::font(11.5), t.text_dim);
    if let Some(badge) = badge {
        let galley = ui.painter().layout_no_wrap(badge.to_string(), theme::font(11.0), Color32::WHITE);
        let pill = Rect::from_center_size(pos2(r.max.x - 10.0 - galley.size().x / 2.0 - 8.0, r.center().y), galley.size() + vec2(16.0, 4.0));
        ui.painter().rect_filled(pill, pill.height() / 2.0, t.accent);
        ui.painter().galley(pill.center() - galley.size() / 2.0, galley, Color32::WHITE);
    }
    live && resp.clicked()
}

/// The drafts kept in this browser. Click a row to keep working in a new tab; its ⋮ (or a right-click)
/// downloads a copy or discards it, after asking.
/// Owner, 2026-11-17: the Google Drive files this browser opened or saved, newest first. A row
/// opens the file from Drive in a new tab (`./?drive=<id>`), so it is saved back there; a file
/// with unsaved changes in this browser says so, and asks whether to open those (`./?draft=…`)
/// or the Drive version.
pub(super) fn drive_list(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let Some(drive) = &app.services.google_drive else { return };
    let files = (drive.recent)(&app.ui.language);
    if files.is_empty() {
        return;
    }
    let kept: Vec<String> = app
        .services
        .browser_recovery
        .as_ref()
        .and_then(|r| (r.drafts)(&app.ui.language))
        .map_or_else(Vec::new, |d| d.into_iter().map(|d| d.id).collect());
    let width = ui.available_width().min(700.0);
    // Clear all at the heading's end, as the Recent list's.
    let mut clear_all = false;
    ui.allocate_ui_with_layout(vec2(width, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.label(RichText::new("Google Drive").font(theme::bold(16.0)).color(t.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            clear_all = ui.button(tl!("Clear all")).on_hover_text(tl!("Take every file off this list. The files stay on Google Drive.")).clicked();
        });
    });
    ui.label(
        RichText::new(tl!("Files you opened or saved on Google Drive in this browser. Saving goes back to the file on Drive."))
            .font(theme::font(12.0))
            .color(t.text_dim),
    );
    ui.add_space(6.0);
    enum Do {
        Drive(String, Option<String>),
        Draft(String),
        Forget(String),
        ForgetAll,
    }
    let mut todo = None;
    for f in &files {
        let unsaved = f.draft.as_ref().filter(|d| kept.contains(d));
        let (r, resp) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
        let spoken = match unsaved {
            Some(_) => format!("{} ({})", f.name, tl!("Unsaved changes in this browser")),
            None => f.name.clone(),
        };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &spoken));
        if ui.rect_contains_pointer(r) {
            ui.painter().rect_filled(r, 4.0, t.hover);
        }
        krub_icons::paint_named(
            ui.painter(),
            Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(20.0, 20.0)),
            "cloud",
            t.text,
            false,
            false,
        );
        let name = ui.painter().layout_no_wrap(f.name.clone(), theme::font(13.0), t.text);
        let clip = Rect::from_min_size(pos2(r.min.x + 40.0, r.min.y), vec2((width - 56.0).max(0.0), r.height()));
        ui.painter().with_clip_rect(clip).galley(pos2(r.min.x + 40.0, r.min.y + 13.0 - name.size().y / 2.0), name, t.text);
        let sub = match unsaved {
            Some(_) => format!("{} · {}", f.when, tl!("Unsaved changes in this browser")),
            None => f.when.clone(),
        };
        ui.painter().text(
            pos2(r.min.x + 40.0, r.min.y + 29.0),
            Align2::LEFT_CENTER,
            sub,
            theme::font(11.0),
            if unsaved.is_some() { t.accent } else { t.text_dim },
        );
        let menu = |ui: &mut Ui, todo: &mut Option<Do>| {
            if let Some(d) = unsaved {
                if crate::widgets::named_icon_menu_item(ui, "keep-writing", tl!("Open with the unsaved changes"), true).clicked() {
                    *todo = Some(Do::Draft(d.clone()));
                    ui.close();
                }
                if crate::widgets::named_icon_menu_item(ui, "cloud", tl!("Open the Google Drive version"), true).clicked() {
                    *todo = Some(Do::Drive(f.id.clone(), Some(d.clone())));
                    ui.close();
                }
            } else if crate::widgets::named_icon_menu_item(ui, "open", tl!("Open"), true).clicked() {
                *todo = Some(Do::Drive(f.id.clone(), None));
                ui.close();
            }
            ui.separator();
            if crate::widgets::named_icon_menu_item(ui, "close", tl!("Remove from list"), true).clicked() {
                *todo = Some(Do::Forget(f.id.clone()));
                ui.close();
            }
            ui.separator();
            if crate::widgets::named_icon_menu_item(ui, "delete", tl!("Clear all"), true).clicked() {
                *todo = Some(Do::ForgetAll);
                ui.close();
            }
        };
        // The ✕ at the row's end, while the row is pointed at.
        let mut remove = false;
        if ui.rect_contains_pointer(r) {
            let x_rect = Rect::from_center_size(pos2(r.max.x - 20.0, r.center().y), vec2(26.0, 26.0));
            let x = ui.interact(x_rect, resp.id.with("remove"), Sense::click());
            x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Remove from list")));
            if x.hovered() {
                ui.painter().rect_filled(x_rect, 4.0, t.pressed);
            }
            icons::paint(ui.painter(), Rect::from_center_size(x_rect.center(), vec2(14.0, 14.0)), Icon::Close, t.text_dim, false);
            remove = x.on_hover_text(tl!("Remove from list")).clicked();
        }
        resp.context_menu(|ui| menu(ui, &mut todo));
        if unsaved.is_some() {
            egui::Popup::menu(&resp).align(egui::RectAlign::BOTTOM_START).show(|ui| menu(ui, &mut todo));
        } else if resp.clicked() {
            todo = Some(Do::Drive(f.id.clone(), None));
        }
        if remove {
            todo = Some(Do::Forget(f.id.clone()));
        }
    }
    if clear_all {
        todo = Some(Do::ForgetAll);
    }
    ui.add_space(20.0);
    match todo {
        Some(Do::Drive(id, draft)) => {
            // Its unsaved changes here are left behind: the Drive version is the file now.
            if let (Some(d), Some(recovery)) = (draft, &app.services.browser_recovery) {
                (recovery.act)(DraftAction::Discard, &d);
            }
            open_in_new_tab(ui, "drive", &id);
        }
        Some(Do::Draft(d)) => open_in_new_tab(ui, "draft", &d),
        Some(Do::Forget(id)) => {
            if let Some(drive) = &app.services.google_drive {
                (drive.forget_recent)(id);
            }
        }
        Some(Do::ForgetAll) => {
            if let Some(drive) = &app.services.google_drive {
                for f in files {
                    (drive.forget_recent)(f.id);
                }
            }
        }
        None => {}
    }
}

pub(super) fn drafts_list(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let Some(recovery) = &app.services.browser_recovery else { return };
    let drafts = (recovery.drafts)(&app.ui.language);
    let width = ui.available_width().min(700.0);
    ui.label(RichText::new(tl!("Drafts on this device")).font(theme::bold(16.0)).color(t.text));
    let note = if app.services.google_drive.is_some() {
        tl!("Kept only in this browser on this device. Save to Google Drive or download a copy to keep it anywhere else.")
    } else {
        tl!("Kept only in this browser on this device. Download a copy to keep it anywhere else.")
    };
    ui.label(RichText::new(note).font(theme::font(12.0)).color(t.text_dim));
    if (recovery.fragile)() {
        let warning = tl!(
            "This browser may remove drafts by itself: when it runs short of space, after a long time without a visit, or when a private window closes."
        );
        ui.label(RichText::new(warning).font(theme::font(12.0)).color(t.text_dim));
    }
    ui.add_space(6.0);
    let Some(mut drafts) = drafts else {
        ui.label(RichText::new(tl!("Loading drafts…")).color(t.text_dim));
        return;
    };
    // A Drive file's unsaved changes show on its row in the Google Drive list, not as a draft.
    let of_drive: Vec<String> =
        app.services.google_drive.as_ref().map_or_else(Vec::new, |d| (d.recent)(&app.ui.language).into_iter().filter_map(|f| f.draft).collect());
    let any = !drafts.is_empty();
    drafts.retain(|d| !of_drive.contains(&d.id));
    if drafts.is_empty() {
        ui.label(
            RichText::new(tl!("Presentations you make here are kept in this browser, so you can pick up where you left off.")).color(t.text_dim),
        );
        // Drive files' unsaved changes are drafts too.
        if any {
            delete_all_drafts(app, ui);
        }
        return;
    }
    let confirm_id = ui.make_persistent_id("web_home_discard_draft");
    let confirm = ui.ctx().data(|d| d.get_temp::<String>(confirm_id));
    let mut action: Option<(DraftAction, String)> = None;
    for draft in &drafts {
        // Every row is a draft until it is discarded, saved elsewhere or not.
        let label = format!("{} ({})", draft.name, tl!("draft"));
        let (r, resp) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        let more_rect = Rect::from_center_size(pos2(r.max.x - 20.0, r.center().y), vec2(26.0, 26.0));
        let more = ui.interact(more_rect, resp.id.with("more"), Sense::click());
        more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("More options")));
        if ui.rect_contains_pointer(r) {
            ui.painter().rect_filled(r, 4.0, t.hover);
        }
        if more.hovered() {
            ui.painter().rect_filled(more_rect, 4.0, t.pressed);
        }
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(22.0, 22.0)), Icon::Slide, t.text, false);
        let name = ui.painter().layout_no_wrap(label.clone(), theme::font(13.0), t.text);
        let clip = Rect::from_min_size(pos2(r.min.x + 40.0, r.min.y), vec2((width - 56.0).max(0.0), r.height()));
        ui.painter().with_clip_rect(clip).galley(pos2(r.min.x + 40.0, r.min.y + 13.0 - name.size().y / 2.0), name, t.text);
        ui.painter().text(pos2(r.min.x + 40.0, r.min.y + 29.0), Align2::LEFT_CENTER, &draft.saved, theme::font(11.0), t.text_dim);
        // Three dots, drawn: the ⋮ menu.
        for dy in [-5.0, 0.0, 5.0] {
            ui.painter().circle_filled(pos2(more_rect.center().x, more_rect.center().y + dy), 1.6, t.text);
        }
        let menu = |ui: &mut Ui, action: &mut Option<(DraftAction, String)>| {
            if crate::widgets::named_icon_menu_item(ui, "keep-writing", tl!("Keep working"), true).clicked() {
                *action = Some((DraftAction::Open, draft.id.clone()));
                ui.close();
            }
            if crate::widgets::named_icon_menu_item(ui, "download", tl!("Download a copy"), true).clicked() {
                *action = Some((DraftAction::Download, draft.id.clone()));
                ui.close();
            }
            ui.separator();
            if crate::widgets::named_icon_menu_item(ui, "delete", tl!("Discard draft…"), true).clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(confirm_id, draft.id.clone()));
                ui.close();
            }
        };
        // Opens leftwards from the ⋮ at the row's end, so it stays inside the window.
        egui::Popup::menu(&more).align(egui::RectAlign::BOTTOM_END).show(|ui| menu(ui, &mut action));
        resp.context_menu(|ui| menu(ui, &mut action));
        if resp.clicked() && !more.clicked() {
            action = Some((DraftAction::Open, draft.id.clone()));
        }
        if confirm.as_deref() == Some(draft.id.as_str()) {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(40.0);
                ui.label(tl!("Permanently discard this draft and its previous copy?"));
                if ui.button(tl!("Discard draft")).clicked() {
                    action = Some((DraftAction::Discard, draft.id.clone()));
                    ui.ctx().data_mut(|d| d.remove::<String>(confirm_id));
                }
                if ui.button(tl!("Cancel")).clicked() {
                    ui.ctx().data_mut(|d| d.remove::<String>(confirm_id));
                }
            });
        }
    }
    if let Some((what, id)) = action {
        if matches!(what, DraftAction::Open) {
            open_in_new_tab(ui, "draft", &id);
        } else if let Some(recovery) = &app.services.browser_recovery {
            (recovery.act)(what, &id);
        }
    }
    delete_all_drafts(app, ui);
}

/// The red "Delete all drafts" button under the drafts and its two confirmations (owner,
/// 2026-11-21): only after both does the host delete every draft kept in this browser.
fn delete_all_drafts(app: &SlideApp, ui: &mut Ui) {
    let red = Tokens::get(ui.ctx()).red;
    ui.add_space(12.0);
    krub_icons::clear_drafts::button(ui, red, true, &|s| tl!(s).to_string());
    if krub_icons::clear_drafts::dialog(ui.ctx(), red, &|s| tl!(s).to_string())
        && let Some(recovery) = &app.services.browser_recovery
    {
        (recovery.act)(DraftAction::DiscardAll, "");
    }
}
