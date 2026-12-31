//! The top slot: KaeKrub's ribbon (`super::ribbon`), and the command palette over it.

use craft::keymap::CommandRef;
use craft::ui::menu::HelpEntry;
use craft::ui::runtime::env::WordTemplate;

use pdfcraft_engine::catalog::{Availability, TOOL_GROUPS};

use crate::PdfCraftApp;

/// Draw the menus, the mode strip and the buttons after it, then the command palette over them.
pub(super) fn show(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    // KaeKrub: the ribbon of the tab chosen in the title bar takes the mode strip's place; the menus are in the
    // title bar.
    // The start page has no ribbon, as the drafts draw it (`01-start`): its cards and chips hold the tools, and the
    // palette still opens over it.
    if !app.hidden_interface().toolbar && app.active.is_some() {
        super::ribbon::show(app, ui);
    }
    if app.palette_open {
        let ctx = ui.ctx().clone();
        let entries = palette_entries(app, &ctx);
        // KaeKrub (draft `12-search`): an empty query lists the tools people open most, under a Tools heading.
        let tools: Vec<CommandRef> = ["edit", "combine", "organize", "comment", "fill_sign", "form", "redact", "scan", "compress", "protect"]
            .into_iter()
            .map(|group| CommandRef::with_params("tool.group", serde_json::json!({ "group": group })))
            .collect();
        // KaeKrub (draft `12-search`): KaeKrub's own face of the palette, wider, with icons and headings.
        let fallback = app.active.is_some().then(|| {
            (
                craft::ui::runtime::env::Label::from(tl_ctx!("KaeKrub ribbon", "In this document").to_owned()),
                WordTemplate::new(tl_ctx!("KaeKrub ribbon", "Find “{text}” in the document")),
            )
        });
        let spec = super::palette::PaletteSpec {
            label: tl!("Find tools and commands").into(),
            entries: &entries,
            suggested: (craft::ui::runtime::env::Label::from(tl_ctx!("KaeKrub ribbon", "Tools").to_owned()), tools),
            found: craft::ui::runtime::env::Label::from(tl_ctx!("KaeKrub ribbon", "Tools").to_owned()),
            fallback,
            hint: tl_ctx!("KaeKrub ribbon", "Try: “Thai digits” “signature” “ocr” · type in Thai or English").into(),
        };
        let mut open = app.palette_open;
        let picked = super::palette::show(ui, &spec, &mut open);
        app.palette_open = open;
        if let Some(text) = picked.fallback {
            find_in_document(app, text);
        }
    }
}

/// What the palette searches: the menus' commands, each ready tool group, and the catalogue items
/// that are not commands of their own.
fn palette_entries(app: &PdfCraftApp, ctx: &egui::Context) -> Vec<HelpEntry> {
    let mut entries = app.menu_bar(ctx).help_entries(crate::menus::shell_target(ctx), &crate::menus::layout_options());
    for group in TOOL_GROUPS {
        if group.availability == Availability::Ready {
            let select = CommandRef::with_params("tool.group", serde_json::json!({ "group": group.id }));
            entries.push(HelpEntry::new(select, tl!(group.label)).with_path([tl!("Tool")]));
        }
        for section in group.sections {
            for item in section.items {
                if item.availability == Availability::Ready && pdfcraft_engine::commands::command(item.command).is_none() {
                    entries.push(HelpEntry::new(item.command, tl!(item.label)).with_path([tl!(group.label)]));
                }
            }
        }
    }
    entries
}

/// KaeKrub: the palette's last row: the find bar opens on the words, its matches found.
pub(crate) fn find_in_document(app: &mut PdfCraftApp, text: String) {
    let Some(view) = app.active.and_then(|i| app.views.get_mut(i)) else { return };
    view.open_find();
    if let Some(find) = view.find.as_mut() {
        find.query = text;
    }
    view.rerun_find();
}
