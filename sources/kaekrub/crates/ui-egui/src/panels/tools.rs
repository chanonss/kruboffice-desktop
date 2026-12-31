use craft::behavior::{DisplayOrder, ItemSource, Selection};
use craft::ui::choice::{Checkbox, Segmented};
use craft::ui::contract::{Bind, Entry, Props as _, Scroll, Show as _, ShowCollection as _, ShowContainer as _, Sizing};
use craft::ui::layout_components::Stack;
use craft::ui::list::{List, ListRow, RowInk};

use super::edit::{edit_panel, stamp_palette};
use super::pills::{self, Tool, section};
use super::{Availability, LeftPanel, PdfCraftApp, ToolGroup, ToolItem, catalog};

/// A display order over `0..len`, keyed by position: the source of a list or grid whose rows the caller builds from
/// its own vector.
pub(super) struct Rows(pub(super) usize);

impl DisplayOrder<usize> for Rows {
    fn len(&self) -> usize {
        self.0
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < self.0).then_some(*key)
    }

    fn text(&self, _: usize) -> Option<std::borrow::Cow<'_, str>> {
        None
    }
}

impl ItemSource<usize> for Rows {}

/// One line of text in the body: a section heading, or a quiet note. It takes its line's height, so the controls
/// and the list after it keep the panel's room.
pub(super) fn caption_row(ui: &mut egui::Ui, text: &str, heading: bool) {
    let label = text.to_owned();
    let list = List::<usize>::new(label.clone()).sizing(Sizing::Content).natural_height(true);
    list.selection(Bind::given(Selection::default())).show_items(ui, &Rows(1), &mut |_, _| {
        let row = ListRow::new(label.clone());
        if heading { row.heading().ink(RowInk::Dimmed) } else { row.ink(RowInk::Muted) }
    });
}

/// Whether the Tools pane offers Back to all tools: Organize pages' panel, and a tool opened from All tools (workspace
/// tabs keep their own panels).
pub(crate) fn back_to_all_tools(app: &PdfCraftApp) -> bool {
    crate::organize_panel::showing(app)
        || (app.left == LeftPanel::Tool("edit") && app.mode != crate::Mode::Edit)
        || (app.mode == crate::Mode::AllTools && matches!(app.left, LeftPanel::Tool(_)))
}

pub fn left_panel(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    // Organize closed another way (the grid's Close, or a page opened from it) closes the tool too,
    // as its panel's Close does, back to the workspace's own panel.
    if app.left == LeftPanel::Tool("organize") && app.active.and_then(|i| app.views.get(i)).is_some_and(|v| !v.organize) {
        app.left = crate::organize_panel::workspace_panel(app.mode);
    }
    // KaeKrub: the style of the Fill & Sign text or comment in hand or selected, at the panel's top (the quick bar's
    // controls; the ribbon has no room for them).
    if app.active.is_some() && crate::hotbar::has_style_controls(app) {
        crate::chrome::ribbon::section_heading(ui, tl_ctx!("KaeKrub ribbon", "Style"));
        crate::hotbar::style_controls(ui, app);
        ui.separator();
    }
    match app.left {
        // Organize pages has its own panel whenever the grid shows (with a document open).
        _ if app.active.is_some() && crate::organize_panel::showing(app) => crate::organize_panel::panel(app, ui),
        LeftPanel::AllTools => all_tools(ui),
        LeftPanel::Tool(id) => match catalog::group(id) {
            Some(g) => tool_detail(app, ui, g),
            None => app.left = LeftPanel::AllTools,
        },
        LeftPanel::CalculationOrder => crate::calc_order_ui::panel(app, ui),
    }
}

/// The All tools sidebar body: the tool list, the first few tools until View more shows them all. Its Expand and
/// Close belong to the dock's group header.
fn all_tools(ui: &mut egui::Ui) {
    // The natural-height list reveals its focused row through the scroll owner around it.
    // KaeKrub: KhianKrub's sections of tool tiles (`chrome::ribbon::all_tools`) in place of the list.
    Stack::new().fill().scroll(Scroll::vertical()).show(ui, |ui, _| crate::chrome::ribbon::all_tools(ui));
}

/// The pill of a tool's item, with whether it works yet.
fn item_pill(app: &PdfCraftApp, item: &'static ToolItem) -> Tool {
    let label = tl!(item.label);
    let pill = Tool::new(item.command, item.icon, label).on(crate::hotbar::current_tool(app) == item.command);
    // KaeKrub (drafts `05`–`08`): a tool that doesn't work yet says "Planned" in words, not a milestone code, and one
    // that needs an AI provider says "AI".
    match item.availability {
        Availability::Ready => pill,
        Availability::Planned(_) => pill.tooltip(format!("{label} · {}", tl!("Planned"))),
        Availability::Provider => pill.tooltip(format!("{label} · AI")),
    }
}

/// Names the `items` that don't work yet, in words under their pills: a pill has no room to say so, and its tooltip
/// shows only under the pointer.
fn planned_parts(ui: &mut egui::Ui, items: &[ToolItem]) {
    let names: Vec<&str> = items.iter().filter(|item| matches!(item.availability, Availability::Planned(_))).map(|item| tl!(item.label)).collect();
    if !names.is_empty() {
        pills::note(ui, &format!("{}: {}", tl!("Planned"), names.join(", ")));
    }
}

/// The detail view for one tool group, dispatching its commands and tool-specific panels. Its Back and Close belong
/// to the dock's group header.
fn tool_detail(app: &mut PdfCraftApp, ui: &mut egui::Ui, g: &'static ToolGroup) {
    if g.id == "edit" {
        edit_panel(app, ui, g);
        return;
    }
    if let Availability::Planned(_) = g.availability {
        // KaeKrub: no milestone codes; the rows marked Planned say which parts are still to come.
        pills::note(ui, tl!("Parts of this tool are still to come; they are marked Planned."));
    }
    if g.id == "measure" {
        crate::measure_ui::panel(app, ui);
        return;
    }
    // Add a stamp: the palette.
    if g.id == "stamp" {
        stamp_palette(app, ui);
        return;
    }
    // Prepare a form: Preview fills the form as a reader would; Edit goes back.
    if g.id == "form" {
        if let Some(view) = app.active.and_then(|i| app.views.get_mut(i)) {
            Checkbox::new(Bind::bound(&mut view.session.prepare.show_tab_numbers)).label(tl!("Show tab numbers").to_owned()).show(ui);
        }
        let entries = [Entry::new(false, tl!("Edit fields").to_owned()), Entry::new(true, tl!("Preview").to_owned())];
        let landed = Segmented::new(tl!("Form mode").to_owned(), Bind::given(app.form_preview), &entries)
            .tooltip(tl!("Try the form as people filling it in will see it").to_owned())
            .show(ui)
            .events
            .landed()
            .cloned();
        if let Some(preview) = landed {
            app.form_preview = preview;
            if preview {
                app.quick_tool = crate::QuickTool::Select;
            }
        }
    }
    // KaeKrub (draft 4): the document's comments and the comment tools are two tabs, unless the Comments side panel
    // already lists the comments.
    if g.id == "comment" && app.active.is_some() && app.right() != Some(crate::RightPanel::Comments) {
        const CONTEXT: &str = "KaeKrub ribbon";
        let key = egui::Id::unique("kaekrub-comment-tab");
        let mut tools = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
        let tab = |icon, name: &str, on| super::floating::Tab { icon, name: name.to_owned(), short: name.to_owned(), on };
        let parts = [tab("tb-messages", tl_ctx!(CONTEXT, "List"), !tools), tab("tb-highlight", tl_ctx!(CONTEXT, "Tools"), tools)];
        if let Some(at) = super::floating::tabs(ui, key, &parts) {
            tools = at == 1;
            ui.data_mut(|d| d.insert_temp(key, tools));
        }
        if !tools {
            super::right::comments_in_tool(app, ui);
            return;
        }
    }
    // The natural-height sections scroll in the panel, whichever tool they belong to.
    Stack::new().label(tl!(g.label).to_owned()).fill().scroll(Scroll::vertical()).show(ui, |ui, _| tool_sections(app, ui, g));
}

/// Fill & Sign's marks, in one strip of icons.
const FILL_MARKS: [&str; 4] = ["sign.fill.check", "sign.fill.cross", "sign.fill.dot", "sign.fill.line"];

/// A tool's sections: its own controls, then its items as pills.
fn tool_sections(app: &mut PdfCraftApp, ui: &mut egui::Ui, g: &'static ToolGroup) {
    let mut run = None;
    if g.id == "fill_sign" {
        // KaeKrub (draft `06-sign`): your saved signatures first, then the marks to fill in.
        section(ui, tl!("Sign yourself"), |ui| {
            if let Some(cmd) = crate::fill_sign::signature_entries(ui, app) {
                run = Some(cmd);
            }
        });
    }
    if g.id == "redact" {
        find_personal(app, ui);
    }
    if g.id == "scan" {
        recognize_here(app, ui);
    }
    for s in g.sections {
        let shown = |item: &&'static ToolItem| {
            g.id != "fill_sign" || !(item.command.starts_with("sign.fill.signature") || item.command.starts_with("sign.fill.initials"))
        };
        let items: Vec<&'static ToolItem> = s.items.iter().filter(shown).collect();
        // Fill & Sign's marks are one strip of icons under its pills.
        let (marks, items): (Vec<_>, Vec<_>) = items.into_iter().partition(|item| FILL_MARKS.contains(&item.command));
        let pills: Vec<Tool> = items.iter().map(|&item| item_pill(app, item)).collect();
        section(ui, tl!(s.title), |ui| {
            let picked = pills::tools(ui, &pills).and_then(|at| items.get(at).copied());
            if let Some(item) = picked {
                run = Some(item.command);
            }
            let strip: Vec<Tool> = marks.iter().map(|&item| item_pill(app, item)).collect();
            let mark = pills::icons(ui, &strip).and_then(|at| marks.get(at).copied());
            if let Some(item) = mark {
                run = Some(item.command);
            }
            planned_parts(ui, s.items);
        });
    }
    if g.id == "fill_sign" {
        // Where the signing happens, not only in Preferences, and once: not also in the Sign
        // menu over the page, where it was easy to miss (#2149).
        section(ui, tl_ctx!("KaeKrub ribbon", "When saving"), |ui| {
            Checkbox::new(Bind::bound(&mut app.flatten_fill_sign_on_save)).label(tl!("Lock into the page when saving").to_owned()).show(ui);
        });
        // KaeKrub (draft `06-sign`): signing with a certificate follows, with what it is for.
        section(ui, tl!("Sign with a certificate"), |ui| {
            if pills::wide(ui, "tb-certificate", tl!("Sign with a certificate…"), true) {
                run = Some("sign.digital");
            }
            pills::note(ui, tl!("A digital signature shows whether the document was changed after it was signed."));
        });
    }
    if let Some(cmd) = run {
        app.run_command(ui.ctx(), cmd);
    }
}

/// Whether the Tools panel shows a tool whose actions sit in a footer pinned under the body: Organize pages' and Redact
/// a PDF's.
pub(crate) fn has_footer(app: &PdfCraftApp) -> bool {
    app.left == LeftPanel::Tool("redact") || (app.active.is_some() && crate::organize_panel::showing(app))
}

/// The Tools panel's pinned footer, in view while the body scrolls: Organize pages' Close and Save pages, or Redact a
/// PDF's mark count, Clear all and Redact all.
pub(crate) fn footer(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    if app.active.is_some() && crate::organize_panel::showing(app) {
        crate::organize_panel::footer(app, ui);
        return;
    }
    let marks = app.active_ids().and_then(|(_, id)| app.session.get(id)).map_or(0, |d| d.redaction_marks());
    if marks > 0 {
        caption_row(
            ui,
            &if marks == 1 { crate::i18n::fmt(tl!("1 mark"), &[]) } else { crate::i18n::fmt(tl!("{n} marks"), &[("n", &marks.to_string())]) },
            false,
        );
    }
    let run = match pills::ending(ui, (tl!("Clear all"), marks > 0), (tl!("Redact all"), marks > 0)) {
        Some(0) => Some("redact.clear"),
        Some(_) => Some("redact.apply"),
        None => None,
    };
    if let Some(cmd) = run {
        app.run_command(ui.ctx(), cmd);
    }
}

/// KaeKrub (draft `07-protect`): tick the kinds of personal information to find, then mark every one found for
/// redaction, without the Find text and redact dialog.
fn find_personal(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    section(ui, tl!("Find personal information"), |ui| personal_kinds(app, ui));
}

fn personal_kinds(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    pills::checks(ui, |ui| {
        for p in pdfcraft_engine::REDACT_PATTERNS {
            let mut on = app.redact_find.contains(&p);
            let was = on;
            Checkbox::new(Bind::bound(&mut on)).label(tl!(p.label()).to_owned()).show(ui);
            if on != was {
                if on {
                    app.redact_find.push(p);
                } else {
                    app.redact_find.retain(|q| *q != p);
                }
                app.redact_find_found = None;
            }
        }
    });
    let ready = app.active.is_some() && !app.redact_find.is_empty();
    if pills::wide(ui, "tb-file-search", tl!("Find and mark"), ready) {
        let ctx = ui.ctx().clone();
        let keep = app.redact_search.clone();
        let mut n = 0;
        for p in app.redact_find.clone() {
            app.redact_search.mode = crate::RedactSearchMode::Patterns;
            app.redact_search.pattern = p;
            n += app.redact_search(&ctx);
        }
        app.redact_search = keep;
        app.redact_find_found = Some(n);
    }
    if let Some(n) = app.redact_find_found {
        let line = if n == 0 {
            tl!("No matches.").to_string()
        } else {
            crate::i18n::fmt(tl!("{n} match(es) marked for redaction."), &[("n", &n.to_string())])
        };
        pills::note(ui, &line);
    }
    pills::note(ui, tl!("Thai and Arabic digits are both found. Text in images isn't found; recognise text (OCR) first."));
    pills::note(ui, tl!("Applying removes the marked text from the file for good once saved."));
}

/// KaeKrub (draft `08-ocr`): recognize text from the panel: which pages, what the result is, how the pictures
/// are cleaned up first, and the run's progress with Stop, without the Recognize text dialog.
fn recognize_here(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    use crate::workflows::ocr_ui::OcrPages;
    use pdfcraft_engine::ocr::OutputMode;
    section(ui, tl!("Read the text in this file"), |ui| {
        let current = usize::from(app.ocr_draft.pages == OcrPages::Current);
        if let Some(at) = pills::choice(ui, tl!("Pages"), &[tl!("All pages"), tl!("This page")], current) {
            app.ocr_draft.pages = if at == 1 { OcrPages::Current } else { OcrPages::All };
        }
        let current = usize::from(app.ocr_draft.output_mode == OutputMode::EditableText);
        if let Some(at) = pills::choice(ui, tl!("Result"), &[tl!("Searchable"), tl!("Editable")], current) {
            app.ocr_draft.output_mode = if at == 1 { OutputMode::EditableText } else { OutputMode::Searchable };
        }
        pills::note(ui, tl!("Searchable keeps the page as it is with the text hidden behind it; Editable turns it into text you can change."));
        let languages = ["th+en", "th", "en"];
        let current = languages.iter().position(|code| *code == app.ocr_draft.language).unwrap_or(0);
        if let Some(at) = pills::choice(ui, tl!("Language"), &[tl!("Thai and English"), tl!("Thai"), tl!("English")], current)
            && let Some(code) = languages.get(at)
        {
            app.ocr_draft.language = (*code).to_owned();
        }
    });
    section(ui, tl!("Clean up before reading"), |ui| {
        pills::checks(ui, |ui| {
            Checkbox::new(Bind::bound(&mut app.ocr_draft.auto_rotate)).label(tl!("Turn pages the right way up").to_owned()).show(ui);
            Checkbox::new(Bind::bound(&mut app.ocr_draft.deskew)).label(tl!("Straighten pages").to_owned()).show(ui);
            Checkbox::new(Bind::bound(&mut app.ocr_draft.denoise)).label(tl!("Remove specks and shadows").to_owned()).show(ui);
        });
    });
    let running = app.ocr_run.as_ref().filter(|r| r.automatic.is_none()).map(|r| r.count.read());
    if let Some((done, total)) = running {
        crate::chrome::ribbon::section_heading(ui, tl!("Reading"));
        let line = crate::i18n::fmt(tl!("Page {done} of {total}"), &[("done", &done.min(total).to_string()), ("total", &total.to_string())]);
        pills::note(ui, &line);
        if pills::wide(ui, "tb-x", tl!("Stop"), true) {
            app.cancel_ocr();
        }
    } else if app.ocr_panel_waiting {
        // The web build downloads the models first; the run starts once they are in.
        if pdfcraft_engine::ocr::engine_unavailable_reason(app.ocr_draft.settings().engine_to_use()).is_none() {
            app.ocr_panel_waiting = false;
            let ctx = ui.ctx().clone();
            if let Err(why) = app.start_ocr(&ctx) {
                app.notify(why);
            }
        } else if let Some(why) = models_failed(app.ocr_draft.settings().engine_to_use()) {
            app.ocr_panel_waiting = false;
            app.notify(why);
        } else {
            pills::note(ui, tl!("Downloading the text recognition models…"));
            if pills::wide(ui, "tb-x", tl!("Stop"), true) {
                app.ocr_panel_waiting = false;
            }
        }
    } else if pills::primary(ui, Some("tb-scan"), tl!("Recognize text"), app.active.is_some()) {
        let ctx = ui.ctx().clone();
        let models_first =
            cfg!(target_arch = "wasm32") && pdfcraft_engine::ocr::engine_unavailable_reason(app.ocr_draft.settings().engine_to_use()).is_some();
        match app.start_ocr(&ctx) {
            // The download has started and said so; read once it is in.
            Err(_) if models_first => app.ocr_panel_waiting = true,
            Err(why) => app.notify(why),
            Ok(()) => {}
        }
    }
}

/// Why the web build's text recognition models could not be downloaded, once that has failed.
fn models_failed(engine: pdfcraft_engine::ocr::EngineChoice) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    if let crate::ocr_web::State::Failed(e) = crate::ocr_web::state(engine) {
        return Some(crate::i18n::fmt(tl!("Couldn't download the text recognition models: {e}"), &[("e", &e)]));
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = engine;
    None
}
