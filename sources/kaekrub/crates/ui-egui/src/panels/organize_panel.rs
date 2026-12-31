//! Organize pages, laid out as Acrobat's panel: the pages selected (typed, or picked by kind from
//! its menu); page options as a row of icon buttons (rotate both ways, delete, extract) and Insert,
//! Replace, Split and Bates numbering; page setup (boxes, crop, transitions, templates, printing);
//! and page labels and properties. It shows whenever the page grid does, so every way into
//! Organize (the tool, the Edit panel, the command, `--organize`) gets the same controls, and the
//! grid's own toolbar keeps only moving pages, their size, Save pages and Close.
//!
//! The page actions queue on the view (`pending_edit`, `pending_action`) exactly as the grid's
//! toolbar did, so they run, refuse and undo the same way.

use craft::pages::ui::PageRangeField;
use craft::ui::contract::{Entry, Scroll, ShowContainer as _};
use craft::ui::layout_components::Stack;
use pdfcraft_engine::Edit;

use super::pills::{self, Tool, section};
use crate::canvas::ViewAction;
use crate::{LeftPanel, PdfCraftApp};

/// Whether the left panel is Organize pages: the tool is chosen, or the active view shows the grid.
pub(crate) fn showing(app: &PdfCraftApp) -> bool {
    app.left == LeftPanel::Tool("organize") || app.active.and_then(|i| app.views.get(i)).is_some_and(|v| v.organize)
}

/// The panel of the workspace Organize was opened from, shown again once Organize closes (by
/// its Close, the grid's Close, or opening a page from the grid): Edit's panel under the Edit
/// tab, as Acrobat goes back to the tool you came from, and All tools otherwise.
pub(crate) fn workspace_panel(mode: crate::Mode) -> LeftPanel {
    match mode {
        crate::Mode::Edit => LeftPanel::Tool("edit"),
        crate::Mode::Convert => LeftPanel::Tool("export"),
        crate::Mode::Sign => LeftPanel::Tool("fill_sign"),
        _ => LeftPanel::AllTools,
    }
}

/// What a row does once clicked.
enum Act {
    Edit(Box<Edit>),
    View(ViewAction),
    Command(&'static str),
}

/// The menu of the page range field: pages by kind.
fn page_menu(info: &pdfcraft_render::DocInfo, n: usize) -> Vec<Entry<Vec<usize>>> {
    use pdfcraft_engine::{PageOrientation as O, PageParity as P, filter_pages};
    let all: Vec<usize> = (0..n).collect();
    let mut entries: Vec<Entry<Vec<usize>>> = [
        ("All pages", P::Both, O::Both),
        ("Even pages", P::Even, O::Both),
        ("Odd pages", P::Odd, O::Both),
        ("Landscape pages", P::Both, O::Landscape),
        ("Portrait pages", P::Both, O::Portrait),
    ]
    .into_iter()
    .map(|(label, parity, orient)| Entry::new(filter_pages(info, &all, parity, orient), tl!(label).to_owned()))
    .collect();
    entries.push(Entry::new(Vec::new(), tl!("None").to_owned()));
    entries
}

/// The Organize pages body. Its Back (`tools.all`) and Close belong to the dock's group header.
// PLAN: the panel's own Close (it also closed the page grid and went back to the workspace's panel) is now the
// dock's Close; pdf-chrome-w13's group header owns closing the grid with it.
pub(crate) fn panel(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    Stack::new().fill().scroll(Scroll::vertical()).show(ui, |ui, _| sections(app, ui));
}

/// What the panel ends with, in view while its sections scroll: Close, and saving what the grid shows.
pub(crate) fn footer(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let Some((index, id)) = app.active_ids() else { return };
    let dirty = app.session.get(id).is_some_and(|doc| doc.dirty);
    let Some(view) = app.views.get_mut(index) else { return };
    match pills::ending(ui, (tl!("Close"), true), (tl!("Save pages"), dirty)) {
        Some(0) => view.organize = false,
        Some(_) => view.pending_action = Some(ViewAction::Save),
        None => {}
    }
}

fn sections(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let Some((index, id)) = app.active_ids() else { return };
    let Some(doc) = app.session.get(id) else { return };
    let info = &doc.info;
    let editable = doc.allows_assembly();
    let n = info.pages.len();
    let mut act: Option<Act> = None;
    let Some(view) = app.views.get_mut(index) else { return };

    let current = view.current();
    let taken = view.target_pages().len();
    section(ui, tl!("Pages selected"), |ui| {
        let selected: Vec<usize> = view.selected.items.clone();
        let entries = page_menu(info, n);
        let picked = PageRangeField::new(tl!("Pages selected").to_owned(), &selected, n, current).menu(&entries).show(ui).picked;
        if let Some(pages) = picked {
            view.select_pages(&pages);
        }
        // KaeKrub (draft `04-pages`): the count of pages the actions take, under the field that names them.
        pills::note(ui, &crate::i18n::trn(crate::i18n::current(), taken as u64, "{n} page selected", "{n} pages selected"));
    });

    let targets = view.target_pages();
    let last = targets.last().copied().unwrap_or(0);
    // A document keeps at least one page.
    let can_delete = editable && targets.len() < n;
    section(ui, tl!("Page options"), |ui| {
        let strip = [
            Tool::new("page.rotate_ccw", "rotate_ccw", tl!("Rotate counterclockwise")).enabled(editable),
            Tool::new("page.rotate", "rotate_cw", tl!("Rotate clockwise")).enabled(editable),
            Tool::new("page.duplicate", "copy", tl!("Duplicate pages")).enabled(editable),
            Tool::new("page.delete", "trash-2", tl!("Delete pages (Delete)")).enabled(can_delete),
        ];
        match pills::icons(ui, &strip) {
            Some(0) => act = Some(Act::Edit(Box::new(Edit::RotatePages { pages: targets.clone(), degrees: -90 }))),
            Some(1) => act = Some(Act::Edit(Box::new(Edit::RotatePages { pages: targets.clone(), degrees: 90 }))),
            Some(2) => act = Some(Act::Command("page.duplicate")),
            Some(_) => act = Some(Act::Edit(Box::new(Edit::DeletePages { pages: targets.clone() }))),
            None => {}
        }
        let tools = [
            Tool::new("page.extract", "file-output", tl!("Extract")).tooltip(tl!("Extract pages to a new document")).enabled(editable),
            Tool::new("page.replace", "replace", tl!("Replace")).enabled(editable),
            Tool::new("page.split", "scissors", tl!("Split")).enabled(editable),
            Tool::new("page.crop", "crop", tl!("Crop pages")),
        ];
        match pills::tools(ui, &tools) {
            Some(0) => act = Some(Act::View(ViewAction::Extract)),
            Some(1) => act = Some(Act::View(ViewAction::ReplacePages)),
            Some(2) => act = Some(Act::View(ViewAction::Split)),
            Some(_) => act = Some(Act::Command("page.crop")),
            None => {}
        }
    });

    // Insert: a blank page the size of the last page selected, or pages from a file.
    let crop = info.pages.get(last).map_or([0.0, 0.0, 612.0, 792.0], |p| p.crop);
    let (w, h) = ((crop[2] - crop[0]).abs().max(1.0) as f64, (crop[3] - crop[1]).abs().max(1.0) as f64);
    section(ui, tl!("Insert pages"), |ui| {
        let tools = [
            Tool::new("page.insert_blank", "file-plus-2", tl!("Blank page")).enabled(editable),
            Tool::new("page.insert", "files", tl!("From a file…")).enabled(editable),
        ];
        match pills::tools(ui, &tools) {
            Some(0) => act = Some(Act::Edit(Box::new(Edit::InsertBlankPage { at: last.saturating_add(1), width: w, height: h }))),
            Some(_) => act = Some(Act::View(ViewAction::InsertFromFile)),
            None => {}
        }
    });
    section(ui, tl!("More page tools"), |ui| {
        let commands = [
            ("page.number", "tag", "Page labels"),
            ("edit.bates", "hash", "Bates numbering"),
            ("page.boxes", "square-dashed-mouse-pointer", "Set page boxes"),
            ("page.properties", "info", "Page properties"),
            ("print.dialog", "printer", "Print pages"),
        ];
        let tools = commands.map(|(id, icon, label)| Tool::new(id, icon, tl!(label)));
        if let Some((id, ..)) = pills::tools(ui, &tools).and_then(|at| commands.get(at)) {
            act = Some(Act::Command(id));
        }
    });

    match act {
        Some(Act::Edit(edit)) => view.session.pending_edit = Some(*edit),
        Some(Act::View(action)) => view.pending_action = Some(action),
        Some(Act::Command(command)) => app.run_command(ui.ctx(), command),
        None => {}
    }
}
