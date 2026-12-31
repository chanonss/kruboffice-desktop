//! KaeKrub: the numbered ribbon tabs in the title bar and the one-line ribbon under them, in KhianKrub's look
//! (KrubOffice's design reference). Every button fires a registered command or opens a tool group, so the ribbon
//! adds no behaviour of its own: the menus, the palette and the automation interface reach the same commands.

use craft::behavior::IconId;
use craft::keymap::CommandRef;
use craft::theme::{CustomVariant, RadiusStep, States, Variant, VariantLook};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::contract::{Props as _, Show as _};
use craft::ui::primitives::IconSpec;
use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use super::glass::token;
use crate::state::LeftPanel;
use crate::{Mode, PdfCraftApp};

/// The section headings' ink in the light theme.
pub(crate) const CINNABAR_INK: Color32 = Color32::from_rgb(0x8f, 0x21, 0x15);

/// What a ribbon button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// Fire a registered command.
    Cmd(&'static str),
    /// Open a tool group's panel (`catalog::TOOL_GROUPS`).
    Group(&'static str),
}

/// One ribbon button: its Tabler icon (`tb-…`, coloured as KhianKrub colours it), what it does, and the short
/// label it shows beside the icon, if any. A button without one is named by its command's or group's name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Item {
    pub(crate) icon: &'static str,
    pub(crate) act: Act,
    pub(crate) text: Option<&'static str>,
}

/// A ribbon entry: a button or a separator.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Entry {
    Item(Item),
    Sep,
}

const fn c(icon: &'static str, cmd: &'static str) -> Entry {
    Entry::Item(Item { icon, act: Act::Cmd(cmd), text: None })
}
const fn ct(icon: &'static str, cmd: &'static str, text: &'static str) -> Entry {
    Entry::Item(Item { icon, act: Act::Cmd(cmd), text: Some(text) })
}
const fn g(icon: &'static str, group: &'static str) -> Entry {
    Entry::Item(Item { icon, act: Act::Group(group), text: None })
}
const fn gt(icon: &'static str, group: &'static str, text: &'static str) -> Entry {
    Entry::Item(Item { icon, act: Act::Group(group), text: Some(text) })
}
const S: Entry = Entry::Sep;

/// The translation context of the ribbon's own words (`packaging/kaekrub/th-kaekrub.tsv`).
pub(crate) const CONTEXT: &str = "KaeKrub ribbon";

/// The tabs: English key (translated under [`CONTEXT`]) and the buttons each shows.
/// Where the View tab is in [`TABS`].
const VIEW_TAB: usize = 7;

pub(crate) const TABS: [(&str, &[Entry]); 8] = [
    ("Home", HOME),
    ("Edit", EDIT),
    ("Pages", PAGES),
    ("Comment", COMMENT),
    ("Forms & sign", SIGN),
    ("Protect", PROTECT),
    ("Tools", TOOLS),
    ("View", VIEW),
];

const HOME: &[Entry] = &[
    c("tb-pointer", "view.select_tool"),
    c("tb-hand-stop", "view.hand_tool"),
    S,
    ct("tb-cursor-text", "edit.edit_text", "Edit text & images"),
    c("tb-text-plus", "edit.text"),
    c("tb-photo-plus", "edit.image"),
    S,
    c("tb-highlight", "comment.highlight"),
    c("tb-note", "comment.note"),
    c("tb-signature", "sign.fill.signature"),
    c("tb-rubber-stamp", "comment.stamp"),
    S,
    c("tb-rotate-clockwise", "page.rotate"),
    c("tb-trash", "page.delete"),
    c("tb-files", "page.combine"),
    S,
    ct("tb-scan", "ocr.recognize", "OCR Thai"),
    g("tb-file-zip", "compress"),
    g("tb-file-export", "export"),
    S,
    c("tb-search", "edit.find"),
    c("tb-replace", "edit.replace"),
    S,
    g("tb-lock", "protect"),
    c("tb-printer", "print.dialog"),
];

const EDIT: &[Entry] = &[
    ct("tb-cursor-text", "edit.edit_text", "Edit text & images"),
    c("tb-text-plus", "edit.text"),
    c("tb-photo-plus", "edit.image"),
    S,
    c("tb-link", "edit.link"),
    c("tb-world", "edit.links_from_urls"),
    S,
    c("tb-layout-navbar", "edit.header_footer"),
    c("tb-droplet-half-2", "edit.watermark"),
    c("tb-palette", "edit.background"),
    c("tb-hash", "edit.bates"),
    S,
    c("tb-paperclip", "edit.attach"),
    c("tb-camera", "edit.snapshot"),
    S,
    c("tb-search", "edit.find"),
    c("tb-replace", "edit.replace"),
    c("tb-abc", "file.word_count"),
];

const PAGES: &[Entry] = &[
    ct("tb-layout-grid", "page.organize", "Page grid"),
    S,
    c("tb-file-plus", "page.insert"),
    c("tb-file", "page.insert_blank"),
    c("tb-trash", "page.delete"),
    c("tb-file-arrow-right", "page.extract"),
    c("tb-scissors", "page.split"),
    c("tb-arrows-exchange", "page.replace"),
    S,
    c("tb-rotate-2", "page.rotate_ccw"),
    c("tb-rotate-clockwise-2", "page.rotate"),
    c("tb-copy", "page.duplicate"),
    c("tb-arrows-sort", "page.reverse"),
    S,
    c("tb-crop", "page.crop"),
    c("tb-border-corners", "page.boxes"),
    c("tb-list-numbers", "page.number"),
    S,
    ct("tb-files", "page.combine", "Combine files"),
    c("tb-file-description", "page.properties"),
];

const COMMENT: &[Entry] = &[
    c("tb-note", "comment.note"),
    c("tb-highlight", "comment.highlight"),
    c("tb-underline", "comment.underline"),
    c("tb-strikethrough", "comment.strikeout"),
    c("tb-wave-sine", "comment.squiggly"),
    c("tb-forms", "comment.freetext"),
    c("tb-message-2", "comment.callout"),
    S,
    c("tb-pencil", "comment.ink"),
    c("tb-square", "comment.square"),
    c("tb-circle", "comment.circle"),
    c("tb-line", "comment.line"),
    c("tb-arrow-narrow-right", "comment.arrow"),
    c("tb-cloud", "comment.cloud"),
    c("tb-polygon", "comment.polygon"),
    S,
    ct("tb-rubber-stamp", "comment.stamp", "Stamp"),
    c("tb-paperclip", "comment.attach"),
    S,
    g("tb-ruler-measure", "measure"),
    S,
    ct("tb-messages", "comment.list", "Comment list"),
    c("tb-layers-subtract", "comment.flatten"),
    c("tb-git-compare", "doc.compare"),
];

const SIGN: &[Entry] = &[
    c("tb-forms", "sign.fill.text"),
    c("tb-check", "sign.fill.check"),
    c("tb-x", "sign.fill.cross"),
    c("tb-point", "sign.fill.dot"),
    c("tb-minus", "sign.fill.line"),
    c("tb-calendar", "sign.fill.date"),
    S,
    ct("tb-signature", "sign.fill.signature", "Signature"),
    c("tb-writing-sign", "sign.fill.initials"),
    c("tb-rubber-stamp", "comment.stamp"),
    S,
    ct("tb-certificate", "sign.digital", "Digital signature"),
    c("tb-rosette-discount-check", "sign.validate"),
    S,
    c("tb-scan", "form.detect"),
    c("tb-checkbox", "form.add.checkbox"),
    c("tb-circle-dot", "form.add.radio"),
    c("tb-selector", "form.add.combo"),
    c("tb-click", "form.add.button"),
    c("tb-table", "form.add.text_table"),
    S,
    c("tb-eraser", "form.clear"),
    c("tb-database-export", "form.export_data"),
    c("tb-database-import", "form.import_data"),
];

const PROTECT: &[Entry] = &[
    gt("tb-lock", "protect", "Add password"),
    S,
    ct("tb-redact", "redact.mark", "Redact"),
    c("tb-file-x", "redact.pages"),
    c("tb-file-search", "redact.search"),
    ct("tb-check", "redact.apply", "Apply redactions"),
    S,
    c("tb-eye-off", "redact.sanitize"),
    S,
    g("tb-file-certificate", "standards"),
    g("tb-accessible", "accessibility"),
    g("tb-shield-check", "certificate"),
];

const TOOLS: &[Entry] = &[
    ct("tb-scan", "ocr.recognize", "OCR Thai"),
    c("tb-wand", "ocr.enhance"),
    c("tb-camera", "ocr.enhance_camera"),
    c("tb-text-spellcheck", "ocr.correct"),
    S,
    gt("tb-file-export", "export", "Convert"),
    g("tb-file-plus", "create"),
    S,
    gt("tb-file-zip", "compress", "Compress"),
    S,
    c("tb-git-compare", "doc.compare"),
    g("tb-ruler-measure", "measure"),
    S,
    g("tb-list-check", "actions"),
    g("tb-color-swatch", "print_production"),
    g("tb-code", "javascript"),
];

const VIEW: &[Entry] = &[
    c("tb-file", "view.layout.single"),
    c("tb-columns-2", "view.layout.two_up"),
    c("tb-arrows-down", "view.continuous"),
    S,
    c("tb-zoom-in", "view.zoom.in"),
    c("tb-zoom-out", "view.zoom.out"),
    c("tb-arrows-horizontal", "view.zoom.fit_width"),
    c("tb-maximize", "view.fit_one_page"),
    S,
    ct("tb-book", "view.read_mode", "Read mode"),
    c("tb-presentation", "view.full_screen"),
    S,
    c("tb-layout-sidebar", "view.side_panel"),
    c("tb-layout-sidebar-right", "view.tools_pane"),
    c("tb-arrows-exchange", "view.panels.swap"),
    c("tb-ruler", "view.rulers"),
    c("tb-grid-3x3", "view.grid"),
    c("tb-magnet", "view.snap_grid"),
    S,
    c("tb-moon", "view.theme"),
    c("tb-rotate", "view.rotate.cw"),
    c("tb-layout-columns", "view.split"),
];

/// Every icon the ribbon names, for the check that each one resolves.
#[cfg(test)]
pub(crate) fn icons() -> impl Iterator<Item = &'static str> {
    TABS.iter().flat_map(|(_, entries)| entries.iter()).filter_map(|e| match e {
        Entry::Item(item) => Some(item.icon),
        Entry::Sep => None,
    })
}

/// The ribbon's icon for a command, so a panel shows a tool with the same one.
pub(crate) fn icon_of(command: &str) -> Option<&'static str> {
    let ribbon = TABS.iter().flat_map(|(_, entries)| entries.iter()).find_map(|e| match e {
        Entry::Item(Item { act: Act::Cmd(cmd), icon, .. }) if *cmd == command => Some(*icon),
        _ => None,
    });
    ribbon.or(match command {
        "ocr.recognize_batch" => Some("tb-files"),
        "redact.properties" => Some("tb-adjustments"),
        "page.crop" => Some("tb-crop"),
        "page.labels" => Some("tb-tag"),
        "protect.password" | "protect.certificate" => Some("tb-lock"),
        "protect.remove_hidden" => Some("tb-eye-off"),
        "protect.properties" => Some("tb-shield-check"),
        "optimize.reduce" => Some("tb-file-zip"),
        "optimize.advanced" => Some("tb-adjustments"),
        "create.blank" => Some("tb-file"),
        "create.images" => Some("tb-photo-plus"),
        "create.file" => Some("tb-file-plus"),
        "create.multiple" | "create.multiple_separate" => Some("tb-files"),
        "create.clipboard" => Some("tb-copy"),
        _ => None,
    })
}

/// Every command the ribbon fires, for the check that each one is registered.
#[cfg(test)]
pub(crate) fn commands() -> impl Iterator<Item = &'static str> {
    TABS.iter().flat_map(|(_, entries)| entries.iter()).filter_map(|e| match e {
        Entry::Item(Item { act: Act::Cmd(cmd), .. }) => Some(*cmd),
        _ => None,
    })
}

/// Every tool group the ribbon opens.
#[cfg(test)]
pub(crate) fn groups() -> impl Iterator<Item = &'static str> {
    TABS.iter().flat_map(|(_, entries)| entries.iter()).filter_map(|e| match e {
        Entry::Item(Item { act: Act::Group(id), .. }) => Some(*id),
        _ => None,
    })
}

/// The tool whose panel a tab brings with it; the others bring All tools.
fn tab_tool(at: usize) -> Option<&'static str> {
    match at {
        2 => Some("organize"),
        3 => Some("comment"),
        5 => Some("redact"),
        6 => Some("scan"),
        _ => None,
    }
}

/// The panel and workspace a tab brings with it: Edit enters the Edit workspace (text editing on), Forms & sign opens
/// Fill & sign, and each of the others its own tool's panel. A panel the user closed stays closed there.
pub(crate) fn choose(app: &mut PdfCraftApp, ctx: &egui::Context, at: usize) {
    app.ribbon_tab = at;
    match at {
        1 => return app.switch_mode(ctx, Mode::Edit, true),
        4 => return app.switch_mode(ctx, Mode::Sign, true),
        // View is the reading tab, with Read mode's own button: it leaves the mode as it is.
        VIEW_TAB if app.mode == Mode::Read => return,
        _ => {}
    }
    let open = app.left_open();
    // Read mode keeps the tools down: a tab of tools leaves it, as production's mode tabs did.
    if app.mode != Mode::AllTools {
        app.switch_mode(ctx, Mode::AllTools, false);
    }
    match tab_tool(at) {
        Some(tool) => app.select_tool(ctx, tool),
        None => app.show_all_tools(ctx),
    }
    app.set_left_open(open);
}

/// The tab labels' size and the room each side of a tab, matching the krub-chrome spec (13.5 pt, 8 pt radius disc).
const TAB_FONT: f32 = 13.5;
const TAB_PAD: f32 = 7.0;
const TAB_DISC: f32 = 16.0;
const MORE_TABS_W: f32 = 26.0;
/// The numbers' ink on their white discs in the dark theme, whose red is lighter.
const DISC_INK: Color32 = Color32::from_rgb(0xa8, 0x29, 0x1a);

/// Which tabs fit in `available` with their full labels, always keeping the active tab visible.
fn fit_tabs(widths: &[f32], active: usize, available: f32, gap: f32) -> Vec<bool> {
    let total: f32 = widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32;
    if total <= available {
        return vec![true; widths.len()];
    }
    let mut fits = vec![false; widths.len()];
    let mut used = MORE_TABS_W;
    if let Some(&w) = widths.get(active) {
        fits[active] = true;
        used += w + gap;
    }
    for (at, &w) in widths.iter().enumerate() {
        if fits[at] {
            continue;
        }
        if used + w + gap <= available {
            fits[at] = true;
            used += w + gap;
        }
    }
    fits
}

/// The numbered tabs, drawn on the bar as pills (as in KhianKrub, KhitKrub and PhutKrub): the shown one solid red with
/// white ink, the others clear until hovered. Tabs that don't fit go into a `»` menu,
/// keeping visible tabs with their labels.
pub(crate) fn tabs(app: &mut PdfCraftApp, ui: &mut egui::Ui, available: f32) {
    const TAB_PILL_H: f32 = 28.0;
    let bar = ui.max_rect();
    let height = bar.height().max(28.0);
    let font = FontId::proportional(TAB_FONT);
    let gap = 2.0;
    let inks = super::bar::Inks::of(ui);
    ui.spacing_mut().item_spacing.x = gap;
    let labels: Vec<String> = TABS.iter().map(|(key, _)| tl_ctx!(CONTEXT, *key).to_owned()).collect();
    let widths: Vec<f32> = labels
        .iter()
        .map(|label| {
            let label_w =
                ui.painter().layout_no_wrap(label.clone(), FontId::new(TAB_FONT, egui::FontFamily::Name("semibold".into())), Color32::WHITE).size().x;
            2.0 * TAB_PAD + TAB_DISC + 6.0 + label_w
        })
        .collect();
    let fits = fit_tabs(&widths, app.ribbon_tab, available, gap);
    for (at, ((label, &width), &fit)) in labels.iter().zip(&widths).zip(&fits).enumerate() {
        if !fit {
            continue;
        }
        let on = app.ribbon_tab == at;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        // The tabs are a tab list: each a Tab, the shown one selected (egui's `selected` reads as toggled, which a tab
        // does not have).
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Tab, true, format!("{} {}", at + 1, label)));
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_selected(on));
        let painter = ui.painter();
        let pill = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), TAB_PILL_H));
        let ink = if on { Color32::WHITE } else { inks.text };
        if on {
            painter.rect_filled(pill, TAB_PILL_H / 2.0, inks.red);
        } else if response.hovered() {
            painter.rect_filled(pill, TAB_PILL_H / 2.0, inks.hover);
        }
        let mid = rect.center().y;
        let centre = Pos2::new(rect.left() + TAB_PAD + TAB_DISC / 2.0, mid);
        let number_ink = if ui.visuals().dark_mode { DISC_INK } else { inks.red };
        painter.circle(centre, TAB_DISC / 2.0, Color32::WHITE, Stroke::new(1.0, inks.border));
        painter.text(centre, egui::Align2::CENTER_CENTER, (at + 1).to_string(), FontId::proportional(9.5), number_ink);
        let face = if on { FontId::new(TAB_FONT, egui::FontFamily::Name("semibold".into())) } else { font.clone() };
        let galley = painter.layout_no_wrap(label.clone(), face, ink);
        let text = Pos2::new(centre.x + TAB_DISC / 2.0 + 6.0, mid - galley.size().y / 2.0);
        painter.galley(text, galley, ink);
        if response.has_focus() {
            painter.rect_stroke(pill.expand(2.0), TAB_PILL_H / 2.0 + 2.0, Stroke::new(2.0, inks.focus), StrokeKind::Inside);
        }
        if response.clicked() {
            choose(app, ui.ctx(), at);
        }
    }
    if fits.contains(&false) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(MORE_TABS_W, height), Sense::click());
        if resp.hovered() {
            let pill = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), TAB_PILL_H));
            ui.painter().rect_filled(pill, TAB_PILL_H / 2.0, inks.hover);
        }
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "»", FontId::proportional(14.0), inks.text);
        let resp = resp.on_hover_text(tl_ctx!(CONTEXT, "More tabs"));
        egui::Popup::menu(&resp).show(|ui| {
            for (at, (label, _fit)) in labels.iter().zip(&fits).enumerate().filter(|(_, (_, fit))| !**fit) {
                if ui.button(format!("{}  {label}", at + 1)).clicked() {
                    choose(app, ui.ctx(), at);
                    ui.close();
                }
            }
        });
    }
}

/// The space from the window's edge to the first capsule, the same as round the side panels.
const EDGE: f32 = krub_glass::GAP;
/// The space between two capsules.
const CAPSULE_GAP: f32 = 9.0;
/// The room inside a capsule before its first button and after its last.
const CAPSULE_ROOM: f32 = 5.0;

/// The ribbon of the shown tab: a capsule for each group of its buttons, as in the other KrubOffice apps.
pub(crate) fn show(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    craft::ui::runtime::env::with_env(ui, |o| o.size = Some(craft::theme::ControlSize::Sm), |ui| show_in(app, ui));
}

fn show_in(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let entries = TABS.get(app.ribbon_tab).map_or(HOME, |(_, e)| *e);
    // Read mode and full screen keep the tools down (production hid its quick toolbar): only the View tab's buttons
    // work there, and the tabs of tools leave Read mode ([`choose`]).
    let tools_down = app.hotbar_hidden() && app.ribbon_tab != VIEW_TAB;
    let bar = ui.max_rect();
    // The capsules sit as far under the tabs' bar as over the ribbon's end.
    let row = craft::ui::runtime::env::Env::of(ui).tokens.size.control.sm;
    let pad = ((bar.height() - row) / 2.0).max(0.0);
    // Every row within a row starts at this height, so none of them sinks below the one it is in.
    ui.spacing_mut().interact_size.y = row;
    // The command search has a capsule of its own at the far end; the rest scrolls when the window is too narrow.
    let search = row + 2.0 * CAPSULE_ROOM + EDGE;
    let rtl = ui.layout().prefer_right_to_left();
    let (groups, end) = if rtl { bar.split_left_right_at_x(bar.left() + search) } else { bar.split_left_right_at_x(bar.right() - search) };
    let (groups, end) = if rtl { (end, groups) } else { (groups, end) };
    let place = |rect: Rect| egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min));
    ui.scope_builder(place(groups), |ui| {
        ui.shrink_clip_rect(groups);
        egui::ScrollArea::horizontal()
            .id_salt("kaekrub-ribbon")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(pad);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(EDGE);
                    ui.add_enabled_ui(!tools_down, |ui| {
                        ui.horizontal(|ui| {
                            for (at, group) in entries.split(|entry| matches!(entry, Entry::Sep)).enumerate() {
                                if at > 0 {
                                    ui.add_space(CAPSULE_GAP);
                                }
                                capsule(ui, |ui| {
                                    for entry in group {
                                        if let Entry::Item(item) = entry {
                                            button(app, ui, item);
                                        }
                                    }
                                });
                            }
                        });
                    });
                    ui.add_space(EDGE);
                });
            });
    });
    ui.scope_builder(place(end), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(pad);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            capsule(ui, |ui| {
                IconButton::command(IconSpec::svg(IconId::new("tb-search")), "view.palette").show(ui);
            });
        });
    });
}

/// One capsule of the ribbon round the buttons `add` draws in a row.
fn capsule(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let face = ui.painter().add(egui::Shape::Noop);
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(CAPSULE_ROOM);
        ui.spacing_mut().item_spacing.x = 3.0;
        add(ui);
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(CAPSULE_ROOM);
    });
    let rect = Rect::from_center_size(row.response.rect.center(), Vec2::new(row.response.rect.width(), krub_icons::chrome::CAPSULE_H));
    ui.painter().set(face, krub_icons::chrome::capsule(rect, ui.visuals().dark_mode));
}

fn button(app: &PdfCraftApp, ui: &mut egui::Ui, item: &Item) {
    let icon = IconSpec::svg(IconId::new(item.icon));
    match item.act {
        Act::Cmd(cmd) => match item.text {
            Some(text) => {
                Button::command(cmd).variant(BARE).icon(icon).label(tl_ctx!(CONTEXT, text)).show(ui);
            }
            None => {
                // A toggle's state, or the tool in hand (the drafts show the pointer or the hand picked).
                let on = crate::commands::catalog::checked(app, &CommandRef::new(cmd)).unwrap_or(false) || crate::hotbar::current_tool(app) == cmd;
                ringed(ui, on, |ui| IconButton::command(icon, cmd).selected(on).show(ui).response);
            }
        },
        Act::Group(id) => {
            let Some(group) = pdfcraft_engine::catalog::group(id) else { return };
            let command = CommandRef::with_params("tool.group", serde_json::json!({ "group": id }));
            let open = app.left_open() && app.left == LeftPanel::Tool(id);
            match item.text {
                Some(text) => {
                    Button::command(command).variant(BARE).icon(icon).label(tl_ctx!(CONTEXT, text)).tooltip(tl!(group.label)).selected(open).show(ui);
                }
                None => {
                    ringed(ui, open, |ui| IconButton::command(icon, command).label(tl!(group.label)).selected(open).show(ui).response);
                }
            }
        }
    }
}

/// [`card`] without a face or an edge of its own, for a button in a capsule: gold while on.
fn bare(tokens: &craft::theme::Tokens) -> VariantLook {
    let c = &tokens.color;
    let clear = craft::theme::Rgba::TRANSPARENT;
    let ink = |color| States::new(color, color, color, c.text.disabled);
    VariantLook::new(States::new(clear, c.state.hover, c.state.pressed, clear), ink(c.text.normal))
        .muted(ink(c.text.muted))
        .edge(States::new(clear, clear, clear, clear))
        .radius(RadiusStep::Button)
}

/// [`bare`] on a button.
const BARE: Variant = Variant::Custom(CustomVariant::new::<craft::ui::buttons::button::ButtonStyleKey>("kaekrub.bare", bare));

/// An icon button in a capsule: with the gold's edge round it while it is on.
fn ringed(ui: &mut egui::Ui, on: bool, show: impl FnOnce(&mut egui::Ui) -> egui::Response) {
    let rect = show(ui).rect;
    if on {
        let edge = token(craft::ui::runtime::env::Env::of(ui).tokens.color.accent.border);
        ui.painter().rect_stroke(rect, rect.height() / 2.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
}

/// KrubOffice's button face: white with a light edge, gold with the same ink while on.
fn card(tokens: &craft::theme::Tokens) -> VariantLook {
    let c = &tokens.color;
    let ink = |color| States::new(color, color, color, c.text.disabled);
    VariantLook::new(States::new(c.surface.raised, c.state.hover, c.state.pressed, c.surface.raised), ink(c.text.normal))
        .muted(ink(c.text.muted))
        .edge(States::new(c.line.border, c.text.muted, c.text.muted, c.line.divider))
        .radius(RadiusStep::Button)
}

/// [`card`] on a button.
pub(crate) const CARD: Variant = Variant::Custom(CustomVariant::new::<craft::ui::buttons::button::ButtonStyleKey>("kaekrub.card", card));
/// [`card`] on a toggle.
pub(crate) const CARD_TOGGLE: Variant =
    Variant::Custom(CustomVariant::new::<craft::ui::buttons::toggle_button::ToggleButtonStyleKey>("kaekrub.card-toggle", card));

/// The All tools panel's sections in KhianKrub's order: heading (translated under [`CONTEXT`]) and tool groups.
const TOOL_SECTIONS: [(&str, &[&str]); 6] = [
    ("Frequently used", &["edit", "scan", "combine", "fill_sign"]),
    ("Create and edit", &["create", "export", "organize", "compress"]),
    ("Review and compare", &["comment", "stamp", "compare", "measure"]),
    ("Forms and signatures", &["form", "certificate"]),
    ("Protect and standards", &["protect", "redact", "standards", "accessibility"]),
    ("Automation", &["actions", "print_production", "search_index", "javascript", "ai"]),
];

/// The Tabler icon a tool group shows in the All tools panel.
pub(crate) fn group_icon(id: &str) -> &'static str {
    match id {
        "edit" => "tb-cursor-text",
        "scan" => "tb-scan",
        "combine" => "tb-files",
        "fill_sign" => "tb-signature",
        "create" => "tb-file-plus",
        "export" => "tb-file-export",
        "organize" => "tb-layout-grid",
        "compress" => "tb-file-zip",
        "comment" => "tb-messages",
        "stamp" => "tb-rubber-stamp",
        "compare" => "tb-git-compare",
        "measure" => "tb-ruler-measure",
        "form" => "tb-forms",
        "certificate" => "tb-certificate",
        "protect" => "tb-lock",
        "redact" => "tb-redact",
        "standards" => "tb-file-certificate",
        "accessibility" => "tb-accessible",
        "actions" => "tb-list-check",
        "print_production" => "tb-color-swatch",
        "search_index" => "tb-file-search",
        "javascript" => "tb-code",
        "ai" => "tb-sparkles",
        _ => "tb-tools",
    }
}

/// A section heading with KhianKrub's gold bar before it.
pub(crate) fn section_heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.0);
    // KhianKrub's panel section titles: semibold at its 12.5-point body size.
    let font = FontId::new(12.5, egui::FontFamily::Name("semibold".into()));
    let ink = if ui.visuals().dark_mode { Color32::from_rgb(0xf3, 0xf4, 0xf6) } else { CINNABAR_INK };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, ink);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), galley.size().y + 6.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let bar = Rect::from_min_size(Pos2::new(rect.left(), rect.top() + 3.0), Vec2::new(3.0, rect.height() - 6.0));
    ui.painter().rect_filled(bar, 1.5, Color32::from_rgb(0xf2, 0xb7, 0x05));
    ui.painter().galley(Pos2::new(rect.left() + 10.0, rect.top() + 3.0), galley, ink);
    ui.add_space(2.0);
}

/// The All tools panel body: each section's tool groups as two columns of equal-width tiles.
pub(crate) fn all_tools(ui: &mut egui::Ui) {
    use craft::ui::contract::Sizing;
    use craft::ui::primitives::HAlign;
    for (heading, ids) in TOOL_SECTIONS {
        let groups: Vec<_> = ids.iter().filter_map(|id| pdfcraft_engine::catalog::group(id)).collect();
        crate::panels::pills::section(ui, tl_ctx!(CONTEXT, heading), |ui| {
            for pair in groups.chunks(2) {
                ui.columns(2, |cols| {
                    for (col, g) in cols.iter_mut().zip(pair) {
                        let command = CommandRef::with_params("tool.group", serde_json::json!({ "group": g.id }));
                        Button::command(command)
                            .variant(CARD)
                            .icon(IconSpec::svg(IconId::new(group_icon(g.id))))
                            .label(tile_name(g))
                            .tooltip(tl!(g.label))
                            .sizing(Sizing::FillWidth)
                            .align(HAlign::Start)
                            .show(col);
                    }
                });
            }
        });
    }
}

/// The name on a tool group's tile, in the interface language.
pub(crate) fn tile_name(g: &pdfcraft_engine::catalog::ToolGroup) -> &'static str {
    tile_label(g.id).map_or(tl!(g.label), |short| tl_ctx!(CONTEXT, short))
}

/// The short name a tool group's tile shows (translated under [`CONTEXT`]); the tooltip gives its full name.
fn tile_label(id: &str) -> Option<&'static str> {
    Some(match id {
        "edit" => "Edit text",
        "scan" => "OCR Thai",
        "combine" => "Combine files",
        "fill_sign" => "Sign",
        "create" => "Create PDF",
        "export" => "Convert",
        "organize" => "Arrange pages",
        "compress" => "Compress",
        "comment" => "Comments",
        "stamp" => "Stamp",
        "compare" => "Compare files",
        "measure" => "Measure",
        "form" => "Make a form",
        "certificate" => "Certificates",
        "protect" => "Password protect",
        "redact" => "Redact",
        "standards" => "PDF/A",
        "accessibility" => "Accessibility",
        "actions" => "Action lists",
        "print_production" => "Print production",
        "search_index" => "Search index",
        "javascript" => "JavaScript",
        "ai" => "AI assistant",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    /// A ribbon button whose command nobody registered, or whose tool group is gone, would sit in the ribbon doing
    /// nothing: every one must reach a command of the app's catalog or a group of the engine's.
    #[test]
    fn every_ribbon_button_reaches_a_command_or_a_tool_group() {
        let catalog = crate::commands::catalog::catalog(false).expect("the command catalog builds");
        let known: std::collections::HashSet<&str> = catalog.defs().iter().map(|def| def.command.id.as_ref()).collect();
        let missing: Vec<&str> = super::commands().filter(|id| !known.contains(id)).collect();
        assert!(missing.is_empty(), "ribbon commands nobody registered: {missing:?}");
        let gone: Vec<&str> = super::groups().filter(|id| pdfcraft_engine::catalog::group(id).is_none()).collect();
        assert!(gone.is_empty(), "ribbon tool groups the engine lacks: {gone:?}");
    }
}
