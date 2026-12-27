//! The macOS menu bar's menus, over the same commands as the ribbon and the File menu. Shown by
//! `krub-mac-menu`, whose first menu (About, Settings, Quit) and standard rows are the same in
//! every KrubOffice app; the desktop app installs it (`apps/gridcraft/src/main.rs`).
//!
//! A row's id is its command, with parameters after a space, or one of this module's own:
//! `dialog:<name>` (with parameters too), `file:<row>` and `export:<format>` (the File menu's),
//! `recent:<path>`, `window:<id>`, `ribbon:<control>` (opens its gallery), `url:<page>`.

use gridcraft_engine::model::{HAlign, Sheet, SheetViewMode, Style, Underline};
use krub_mac_menu::{self as mac, Bar, Entry, Item, Menu, Picked, Row, Source, command};
use serde_json::{Value, json};

use crate::SheetApp;
use crate::backstage::{Page, menu as file};

use Item::{Do, Fill, Key, Line, Sub};

const EDIT: &[Item] = &[
    Key("Undo", "edit.undo", "Cmd+Z"),
    Key("Redo", "edit.redo", "Cmd+Shift+Z"),
    Line,
    Key("Cut", "edit.cut", "Cmd+X"),
    Key("Copy", "edit.copy", "Cmd+C"),
    Key("Paste", "edit.paste", "Cmd+V"),
    Do("Paste Values", r#"edit.pasteSpecial {"what":"values"}"#),
    Key("Paste Special…", "dialog:pasteSpecial", "Ctrl+Cmd+V"),
    Line,
    Key("Select All", "edit.selectAll", "Cmd+A"),
    Line,
    Key("Fill Down", "edit.fillDown", "Cmd+D"),
    Key("Fill Right", "edit.fillRight", "Cmd+R"),
    Do("Series…", "dialog:series"),
    Key("Flash Fill", "edit.flashFill", "Ctrl+E"),
    Line,
    Sub(
        "Clear",
        &[
            Do("Clear All", "edit.clearAll"),
            Do("Clear Formats", "edit.clearFormats"),
            Do("Clear Contents", "edit.clearContents"),
            Do("Clear Comments and Notes", "edit.clearComments"),
        ],
    ),
    Key("Delete…", "dialog:deleteCells", "Cmd+Minus"),
    Do("Delete Sheet", "home.deleteSheet"),
    Line,
    Key("Find…", "dialog:find", "Cmd+F"),
    Key("Replace…", r#"dialog:find {"replace":true}"#, "Ctrl+H"),
    Key("Go To…", "dialog:goTo", "Ctrl+G"),
    Do("Go To Special…", "dialog:goToSpecial"),
];

const VIEW: &[Item] = &[
    Do("Normal", "view.normal"),
    Do("Page Layout", "view.pageLayout"),
    Do("Page Break Preview", "view.pageBreakPreview"),
    Line,
    Do("Formula Bar", "view.formulaBar"),
    Do("Gridlines", "view.gridlines"),
    Do("Headings", "view.headings"),
    Do("Comments pane", "review.showComments"),
    Line,
    Do("Zoom…", "dialog:zoom"),
    Do("Zoom to 100%", r#"view.zoom {"percent":100}"#),
    Do("Zoom to Selection", "view.zoomToSelection"),
    Line,
    Do("Freeze Panes", "view.freezePanes"),
    Do("Freeze Top Row", "view.freezeTopRow"),
    Do("Freeze First Column", "view.freezeFirstColumn"),
    Do("Unfreeze Panes", "view.unfreezePanes"),
    Do("Split", "view.split"),
    Line,
    Sub(
        "Display Theme",
        &[
            Do("System", r#"view.theme {"mode":"system"}"#),
            Do("Light", r#"view.theme {"mode":"light"}"#),
            Do("Dark", r#"view.theme {"mode":"dark"}"#),
        ],
    ),
    Key("Collapse Ribbon", "view.collapseRibbon", "Cmd+Alt+R"),
];

const INSERT: &[Item] = &[
    Key("Cells…", "dialog:insertCells", "Cmd+Shift+="),
    Do("Rows", "home.insertRows"),
    Do("Columns", "home.insertColumns"),
    Do("Sheet", "home.insertSheet"),
    Line,
    Key("Table", "insert.table", "Cmd+T"),
    Do("PivotTable", "insert.pivotTable"),
    Sub(
        "Chart",
        &[
            Do("Recommended Charts", "insert.recommendedCharts"),
            Line,
            Do("Clustered Column", r#"insert.chart {"type":"column","subtype":""}"#),
            Do("Clustered Bar", r#"insert.chart {"type":"bar","subtype":""}"#),
            Do("Line", r#"insert.chart {"type":"line","subtype":""}"#),
            Do("Area", r#"insert.chart {"type":"area","subtype":""}"#),
            Do("Pie", r#"insert.chart {"type":"pie","subtype":""}"#),
            Do("Doughnut", r#"insert.chart {"type":"doughnut","subtype":""}"#),
        ],
    ),
    Do("Sparklines…", "dialog:sparkline"),
    Do("Slicer", "insert.slicer"),
    Line,
    Do("Picture…", "dialog:insertPicture"),
    Sub(
        "Shapes",
        &[
            Do("Line", r#"insert.shape {"kind":"line"}"#),
            Do("Arrow", r#"insert.shape {"kind":"arrow"}"#),
            Do("Rectangle", r#"insert.shape {"kind":"rect"}"#),
            Do("Rounded Rectangle", r#"insert.shape {"kind":"roundRect"}"#),
            Do("Oval", r#"insert.shape {"kind":"ellipse"}"#),
            Do("Diamond", r#"insert.shape {"kind":"diamond"}"#),
            Line,
            Do("All Shapes…", "ribbon:insert.shape"),
        ],
    ),
    Do("Icons", "ribbon:insert.icons"),
    Do("Text Box", "insert.textBox"),
    Do("Decorative Text", "ribbon:insert.wordArt"),
    Line,
    Key("Link…", "dialog:insertLink", "Cmd+K"),
    Do("QR Code…", "dialog:qrCode"),
    Do("Symbol", "ribbon:insert.symbol"),
    Do("Equation", "dialog:equation"),
    Do("Checkbox", "insert.checkbox"),
    Line,
    Do("New Comment", r#"dialog:comment {"threaded":true}"#),
    Do("New Note", r#"dialog:comment {"threaded":false}"#),
];

const FORMAT: &[Item] = &[
    Key("Cells…", "dialog:formatCells", "Cmd+1"),
    Line,
    Key("Bold", "home.bold", "Cmd+B"),
    Key("Italic", "home.italic", "Cmd+I"),
    Key("Underline", "home.underline", "Cmd+U"),
    Do("Strikethrough", "home.strikethrough"),
    Key("Increase Font Size", "home.increaseFontSize", "Cmd+Shift+."),
    Key("Decrease Font Size", "home.decreaseFontSize", "Cmd+Shift+,"),
    Line,
    Key("Align Left", "home.alignLeft", "Cmd+L"),
    Key("Center", "home.alignCenter", "Cmd+E"),
    Do("Align Right", "home.alignRight"),
    Do("Wrap Text", "home.wrapText"),
    Sub(
        "Merge Cells",
        &[
            Do("Merge & Center", "home.mergeCenter"),
            Do("Merge Across", "home.mergeAcross"),
            Do("Merge Cells", "home.mergeCells"),
            Do("Unmerge Cells", "home.unmergeCells"),
        ],
    ),
    Sub(
        "Number Format",
        &[
            Do("General", r#"home.numberFormat {"format":"General"}"#),
            Do("Number", r#"home.numberFormat {"format":"Number"}"#),
            Do("Currency", r#"home.numberFormat {"format":"Currency"}"#),
            Do("Accounting", r#"home.numberFormat {"format":"Accounting"}"#),
            Do("Short Date", r#"home.numberFormat {"format":"Short Date"}"#),
            Do("Long Date", r#"home.numberFormat {"format":"Long Date"}"#),
            Do("Thai Long Date", r#"home.numberFormat {"format":"Thai Long Date"}"#),
            Do("Time", r#"home.numberFormat {"format":"Time"}"#),
            Do("Percentage", r#"home.numberFormat {"format":"Percentage"}"#),
            Do("Text", r#"home.numberFormat {"format":"Text"}"#),
            Line,
            Do("More Number Formats…", r#"dialog:formatCells {"tab":"Number"}"#),
        ],
    ),
    Line,
    Sub(
        "Row",
        &[
            Do("Row Height…", "dialog:rowHeight"),
            Do("AutoFit Row Height", "home.autofitRowHeight"),
            Line,
            Key("Hide Rows", "home.hideRows", "Cmd+9"),
            Key("Unhide Rows", "home.unhideRows", "Cmd+Shift+9"),
        ],
    ),
    Sub(
        "Column",
        &[
            Do("Column Width…", "dialog:columnWidth"),
            Do("AutoFit Column Width", "home.autofitColumnWidth"),
            Line,
            Key("Hide Columns", "home.hideColumns", "Cmd+0"),
            Key("Unhide Columns", "home.unhideColumns", "Cmd+Shift+0"),
        ],
    ),
    Sub(
        "Sheet",
        &[
            Do("Rename Sheet…", "dialog:renameSheet"),
            Do("Move or Copy…", "dialog:moveSheet"),
            Sub(
                "Tab Color",
                &[
                    Do("No Color", r#"sheet.tabColor {"color":"none"}"#),
                    Line,
                    Do("Red", r##"sheet.tabColor {"color":"#C62828"}"##),
                    Do("Orange", r##"sheet.tabColor {"color":"#EF6C00"}"##),
                    Do("Yellow", r##"sheet.tabColor {"color":"#F9C80E"}"##),
                    Do("Green", r##"sheet.tabColor {"color":"#2E7D32"}"##),
                    Do("Blue", r##"sheet.tabColor {"color":"#1565C0"}"##),
                    Do("Purple", r##"sheet.tabColor {"color":"#6A1B9A"}"##),
                ],
            ),
            Line,
            Do("Hide Sheet", "sheet.hide"),
            Do("Unhide Sheet…", "dialog:unhideSheet"),
        ],
    ),
    Line,
    Do("Conditional Formatting…", "dialog:manageRules"),
    Do("Format as Table", "home.formatAsTable"),
];

const FORMULAS: &[Item] = &[
    Key("AutoSum", "formulas.autoSum", "Cmd+Shift+T"),
    Do("Insert Function…", "dialog:insertFunction"),
    Line,
    Key("Define Name…", "dialog:defineName", "Cmd+F3"),
    Do("Name Manager…", "dialog:nameManager"),
    Do("Create from Selection", "formulas.createFromSelection"),
    Line,
    Key("Show Formulas", "formulas.showFormulas", "Ctrl+`"),
    Do("Trace Precedents", "formulas.tracePrecedents"),
    Do("Trace Dependents", "formulas.traceDependents"),
    Do("Remove Arrows", "formulas.removeArrows"),
    Do("Error Checking…", "dialog:errorChecking"),
    Do("Evaluate Formula…", "dialog:evaluateFormula"),
    Do("Watch Window", "dialog:watch"),
    Line,
    Do("Calculate Now", "formulas.calculateNow"),
];

const DATA: &[Item] = &[
    Do("Import a text or CSV file", "dialog:open"),
    Do("Refresh All", "data.refreshAll"),
    Line,
    Key("Sort…", "dialog:sort", "Cmd+Shift+R"),
    Do("Sort A to Z", "data.sortAscending"),
    Do("Sort Z to A", "data.sortDescending"),
    Key("Filter", "data.filter", "Cmd+Shift+L"),
    Do("Clear Filter", "data.clearFilter"),
    Do("Advanced Filter", "dialog:advancedFilter"),
    Line,
    Do("Text to Columns…", "dialog:textToColumns"),
    Do("Remove Duplicates…", "dialog:removeDuplicates"),
    Do("Dropdown…", "dialog:dropdown"),
    Do("Data Validation…", "dialog:dataValidation"),
    Line,
    Key("Group", "data.group", "Cmd+Shift+K"),
    Key("Ungroup", "data.ungroup", "Cmd+Shift+J"),
    Do("Show Detail", "data.showDetail"),
    Do("Hide Detail", "data.hideDetail"),
    Do("Subtotal…", "dialog:subtotal"),
];

const TOOLS: &[Item] = &[
    Do("Spelling…", "dialog:spelling"),
    Do("Workbook Statistics", "dialog:statistics"),
    Do("Check Accessibility", "dialog:accessibility"),
    Line,
    Do("Protect Sheet…", "dialog:protectSheet"),
    Do("Protect Workbook", "file:protect"),
    Line,
    Do("Goal Seek…", "dialog:goalSeek"),
    Do("Solver", "dialog:solver"),
    Do("Forecast Sheet", "dialog:forecastSheet"),
    Line,
    Do("Macros…", "dialog:macros"),
    Do("Record Macro…", "dialog:recordMacro"),
    Do("Agent Control (MCP)…", "dialog:agents"),
];

const WINDOW: &[Item] = &[
    Do("New Window", "view.newWindow"),
    Do("Arrange All", "dialog:arrangeAll"),
    Line,
    Do("Next Sheet", "sheet.next"),
    Do("Previous Sheet", "sheet.previous"),
    Fill("windows"),
];

const HELP: &[Item] = &[
    Key("Search commands…", "dialog:commandSearch", "Cmd+Shift+P"),
    Line,
    Do("Report a Problem", "url:https://bugs.kruboffice.app/"),
    Do("Suggest an Idea", "url:https://ideas.kruboffice.app/"),
    Do("KrubOffice Website", "url:https://kruboffice.app/"),
];

const MENUS: [(&str, &[Item]); 8] = [
    ("File", &[Fill("file")]),
    ("Edit", EDIT),
    ("View", VIEW),
    ("Insert", INSERT),
    ("Format", FORMAT),
    ("Formulas", FORMULAS),
    ("Data", DATA),
    ("Tools", TOOLS),
];

/// Rows about the app, which need no workbook.
const ALWAYS: [&str; 8] =
    ["file:blank", "file:new", "file:open", "file:recover", "dialog:commandSearch", "dialog:agents", "view.theme", "view.collapseRibbon"];

/// The menus as the app is now.
pub fn bar(app: &SheetApp) -> Bar {
    let now = Now {
        app,
        // A dialog has the keyboard. Find and File's windows leave the sheet to work on.
        busy: app.message.is_some() || app.dialog.as_ref().is_some_and(|d| d.name != "find"),
        style: crate::ribbon::selected_style(app),
    };
    let menus = MENUS.iter().map(|(title, items)| Menu { title: now.label(title), entries: mac::entries(&now, items) }).collect();
    Bar {
        app: now.label("KhitKrub"),
        thai: app.ui.language == crate::i18n::Language::Th,
        updates: true,
        menus,
        window: mac::entries(&now, WINDOW),
        help: mac::entries(&now, HELP),
    }
}

struct Now<'a> {
    app: &'a SheetApp,
    busy: bool,
    /// The active cell's, or the selected text box's.
    style: Style,
}

impl Now<'_> {
    fn sheet(&self) -> Option<&Sheet> {
        self.app.session.active()?.wb.active()
    }

    fn enabled(&self, id: &str) -> bool {
        let (cmd, _) = command(id);
        // What has the keyboard, a text field too, answers these.
        if matches!(cmd, "edit.cut" | "edit.copy" | "edit.paste" | "edit.undo" | "edit.redo" | "edit.selectAll") || cmd.starts_with("url:") {
            return true;
        }
        if self.busy {
            return false;
        }
        match gridcraft_engine::find_command(cmd) {
            Some(spec) => (spec.enabled)(&self.app.session).is_ok(),
            None => self.app.session.active().is_some() || ALWAYS.contains(&cmd) || cmd.starts_with("recent:"),
        }
    }

    fn checked(&self, id: &str) -> Option<bool> {
        let (app, font, align) = (self.app, &self.style.font, &self.style.align);
        let sheet = self.sheet();
        let view = |v: SheetViewMode| sheet.is_some_and(|s| s.view == v);
        Some(match id {
            "view.normal" => view(SheetViewMode::Normal),
            "view.pageLayout" => view(SheetViewMode::PageLayout),
            "view.pageBreakPreview" => view(SheetViewMode::PageBreakPreview),
            "view.formulaBar" => app.session.prefs.formula_bar,
            "view.gridlines" => sheet.is_some_and(|s| s.show_gridlines),
            "view.headings" => sheet.is_some_and(|s| s.show_headings),
            "review.showComments" => app.session.comments_pane,
            "view.collapseRibbon" => app.ui.ribbon_collapsed,
            r#"view.theme {"mode":"system"}"# => app.ui.theme_mode() == "system",
            r#"view.theme {"mode":"light"}"# => app.ui.theme_mode() == "light",
            r#"view.theme {"mode":"dark"}"# => app.ui.theme_mode() == "dark",
            "home.bold" => font.bold,
            "home.italic" => font.italic,
            "home.underline" => font.underline != Underline::None,
            "home.strikethrough" => font.strike,
            "home.alignLeft" => align.h == HAlign::Left,
            "home.alignCenter" => align.h == HAlign::Center,
            "home.alignRight" => align.h == HAlign::Right,
            "home.wrapText" => align.wrap,
            "formulas.showFormulas" => sheet.is_some_and(|s| s.show_formulas),
            "data.filter" => sheet.is_some_and(|s| s.autofilter.is_some()),
            _ => return None,
        })
    }

    fn plain(&self, label: impl Into<String>, id: String) -> Entry {
        let on = self.enabled(&id);
        Row::new(id, label).enabled(on).into()
    }

    /// The File menu's rows, without those of the first menu and Help.
    fn file(&self) -> Vec<Entry> {
        let mut out: Vec<Entry> = Vec::new();
        for group in file::groups(false) {
            let rows: Vec<Entry> = group
                .into_iter()
                .filter(|id| !matches!(*id, "settings" | "commands" | "update" | "about" | "protect"))
                .map(|id| {
                    let label = file::label(id, self.app.ui.language);
                    let keys = match id {
                        "recent" => return Entry::Sub(label.into(), self.recent()),
                        "export" => return Entry::Sub(label.into(), self.export()),
                        "blank" => Some("Cmd+N"),
                        "open" => Some("Cmd+O"),
                        "save" => Some("Cmd+S"),
                        "saveAs" => Some("Cmd+Shift+S"),
                        "print" => Some("Cmd+P"),
                        "close" => Some("Cmd+W"),
                        _ => None,
                    };
                    let id = format!("file:{id}");
                    let on = self.enabled(&id);
                    // The grid takes keys only while no text field has them; a file is saved all the same.
                    Row::new(id, label).shortcut(keys).enabled(on).as_row().into()
                })
                .collect();
            if rows.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push(Entry::Line);
            }
            let prints = group_prints(&rows);
            out.extend(rows);
            if prints {
                out.push(self.plain(self.label("Page Setup…"), "dialog:pageSetup".into()));
            }
        }
        out
    }

    fn recent(&self) -> Vec<Entry> {
        if self.busy {
            return Vec::new();
        }
        let mut out: Vec<Entry> = self
            .app
            .ui
            .recent
            .iter()
            .take(file::RECENT)
            .map(|path| self.plain(krub_icons::file_menu::shorten(&crate::backstage::split_path(path).0, 44), format!("recent:{path}")))
            .collect();
        if !out.is_empty() {
            out.push(Entry::Line);
            out.push(self.plain(self.app.ui.language.tr_or("All recent workbooks…", "More workbooks"), "recent:".into()));
        }
        out
    }

    fn export(&self) -> Vec<Entry> {
        if !self.enabled("file:export") {
            return Vec::new();
        }
        let label = |format: &str, label: &'static str| file::export_label(self.app.ui.language, format, label);
        file::EXPORTS.iter().map(|(format, l, ending)| self.plain(format!("{} ({ending})", label(format, l)), format!("export:{format}"))).collect()
    }

    /// The open workbook windows, the active one ticked.
    fn windows(&self) -> Vec<Entry> {
        let mut out = vec![Entry::Line];
        for w in self.app.open_windows() {
            out.push(Row::new(format!("window:{}", w.window), w.label()).enabled(!self.busy).checked(Some(w.active)).into());
        }
        if out.len() == 1 { Vec::new() } else { out }
    }
}

fn group_prints(rows: &[Entry]) -> bool {
    rows.iter().any(|e| matches!(e, Entry::Row(r) if r.id == "file:print"))
}

impl Source for Now<'_> {
    fn label(&self, english: &str) -> String {
        self.app.ui.language.tr(english).to_string()
    }

    fn row(&self, label: String, id: &str, keys: Option<&str>) -> Row {
        let row = Row::new(id, label).shortcut(keys).enabled(self.enabled(id)).checked(self.checked(id));
        match id {
            // The window system gives these to what has the keyboard, with the clipboard's content.
            "edit.cut" | "edit.copy" | "edit.paste" => row.as_row(),
            // What these keys do depends on what has the keyboard: a text field or the sheet.
            "edit.undo" | "edit.redo" | "edit.selectAll" => row.as_key(),
            // Keys only the menu bar has.
            r#"dialog:find {"replace":true}"# | "dialog:goTo" | "dialog:pasteSpecial" | "dialog:commandSearch" | "view.collapseRibbon" => {
                row.as_row()
            }
            _ => row,
        }
    }

    fn fill(&self, name: &str) -> Vec<Entry> {
        match name {
            "file" => self.file(),
            "windows" => self.windows(),
            _ => Vec::new(),
        }
    }
}

/// Does what was chosen in the menu bar. `viewport` is the active workbook's window.
pub fn act(app: &mut SheetApp, ctx: &egui::Context, viewport: egui::ViewportId, picked: Picked, keys: &mut mac::Keys) {
    let id = match picked {
        Picked::Key(key, held) => {
            ctx.request_repaint_of(viewport);
            return keys.press(viewport, key, held);
        }
        Picked::Row(id) => id,
    };
    let (cmd, params) = command(&id);
    let params: Value = serde_json::from_str(params).unwrap_or_default();
    // A path may have spaces: its row has no parameters.
    if let Some(path) = id.strip_prefix("recent:") {
        return if path.is_empty() { app.open_backstage(Page::Open) } else { app.open_path(path) };
    }
    match cmd.split_once(':') {
        Some(("dialog", name)) => return app.open_dialog(name, params),
        Some(("file", row)) => return file::act(app, row),
        Some(("export", format)) => return file::export(app, format),
        Some(("window", window)) => return app.run_or_alert("view.switchWindows", json!({"window": window.parse::<u64>().ok()})),
        Some(("ribbon", control)) => {
            if let Some(control) = ["insert.shape", "insert.icons", "insert.wordArt", "insert.symbol"].into_iter().find(|c| *c == control) {
                app.open_ribbon_control("Insert", control);
            }
            return;
        }
        Some(("url", _)) => {
            if let (Some(open), Some(url)) = (&app.services.open_url, cmd.strip_prefix("url:")) {
                open(url);
            }
            return;
        }
        _ => {}
    }
    match cmd {
        mac::ABOUT => file::act(app, "about"),
        mac::SETTINGS => file::act(app, "settings"),
        mac::UPDATES => file::act(app, "update"),
        // Asks about each unsaved workbook first, which AppKit's own Quit would skip.
        mac::QUIT => app.request_quit(ctx),
        // A text field answers with its own text, the sheet with the selected cells.
        "edit.cut" => ctx.send_viewport_cmd_to(viewport, egui::ViewportCommand::RequestCut),
        "edit.copy" => ctx.send_viewport_cmd_to(viewport, egui::ViewportCommand::RequestCopy),
        "edit.paste" => ctx.send_viewport_cmd_to(viewport, egui::ViewportCommand::RequestPaste),
        "formulas.tracePrecedents" | "formulas.traceDependents" => {
            if let Ok(arrows) = app.run(cmd, params) {
                app.grid.trace = crate::grid::Trace::new(app, arrows);
            }
        }
        "formulas.removeArrows" => app.grid.trace = None,
        "view.zoomToSelection" => {
            let r = app.grid.cells_rect.map_or(egui::vec2(1200.0, 700.0), |r| r.size());
            app.run_or_alert(cmd, json!({"viewWidth": r.x, "viewHeight": r.y}));
        }
        "review.showComments" => {
            app.run_or_alert(cmd, json!({"on": !app.session.comments_pane}));
            // Two panes don't fit beside the sheet, as with the ribbon's button.
            if app.session.comments_pane {
                app.grid.pane = None;
            }
        }
        _ => app.run_or_alert(cmd, params),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;
    use gridcraft_engine::Session;

    fn app() -> SheetApp {
        let mut session = Session::new();
        session.new_workbook();
        let mut app = SheetApp::new(session, Default::default());
        app.ui.recent = vec!["/books/My Sales.xlsx".into()];
        app
    }

    fn row(app: &SheetApp, id: &str) -> Row {
        bar(app).rows().into_iter().find(|r| r.id == id).cloned().unwrap_or_else(|| panic!("no row {id}"))
    }

    fn pick(app: &mut SheetApp, id: &str) {
        act(app, &egui::Context::default(), egui::ViewportId::ROOT, Picked::Row(id.into()), &mut mac::Keys::default());
    }

    /// Every row the constants write, with its label.
    fn written() -> Vec<(&'static str, Option<&'static str>)> {
        fn walk(items: &[Item], out: &mut Vec<(&'static str, Option<&'static str>)>) {
            for i in items {
                match *i {
                    Do(label, id) | Key(label, id, _) => out.push((label, Some(id))),
                    Sub(label, inner) => {
                        out.push((label, None));
                        walk(inner, out);
                    }
                    Line | Fill(_) => {}
                }
            }
        }
        let mut out = Vec::new();
        for (title, items) in MENUS.iter().chain(&[("Window", WINDOW), ("Help", HELP)]) {
            out.push((*title, None));
            walk(items, &mut out);
        }
        out
    }

    #[test]
    fn every_row_has_its_own_id_and_shortcut_and_thai_words() {
        assert_eq!(bar(&app()).problems(), Vec::<String>::new());
        let missing: Vec<_> = written().into_iter().map(|w| w.0).filter(|l| Language::Th.tr(l) == *l).collect();
        assert_eq!(missing, Vec::<&str>::new(), "add to i18n/th.rs");
    }

    /// Chosen in a new workbook, every row finds its command or dialog, with parameters it takes. One
    /// that needs more (a table for a slicer) says so.
    #[test]
    fn every_row_does_something() {
        for id in written().into_iter().filter_map(|w| w.1) {
            let mut app = app();
            let (cmd, params) = command(id);
            assert!(serde_json::from_str::<Value>(params).is_ok(), "{id}: parameters");
            pick(&mut app, id);
            let said = app.message.as_ref().map_or("", |m| m.1.as_str());
            for wrong in ["unknown", "no command", "missing", "must be"] {
                assert!(!said.contains(wrong), "{id}: {said}");
            }
            if let Some(name) = cmd.strip_prefix("dialog:").filter(|n| !matches!(*n, "open" | "watch")) {
                assert!(app.dialog.is_some() || app.message.is_some(), "{id}: no dialog {name}");
            }
        }
    }

    /// The menu shows the keys the sheet answers to: each one pressed there does what a click does.
    #[test]
    fn shortcuts_are_the_sheets_own() {
        let state = |app: &SheetApp| {
            let sheet = app.session.active().and_then(|d| d.wb.active()).cloned();
            let selected = app.session.active().map(|d| format!("{:?}", d.selection));
            (sheet, selected, app.dialog.as_ref().map(|d| (d.name.to_string(), d.tab.clone())), app.message.clone())
        };
        for r in bar(&app()).rows() {
            let Some((key, held)) = r.shortcut.as_deref().and_then(mac::parse_shortcut).filter(|_| r.acts != mac::Acts::AsRow) else { continue };
            let (mut clicked, mut pressed) = (app(), app());
            if r.acts == mac::Acts::Each {
                pick(&mut clicked, &r.id);
            } else {
                clicked.run_or_alert(&r.id, json!({}));
            }
            match crate::keymap::lookup(key, Some(key), held, true) {
                Some(crate::keymap::Shortcut::Run(id, params)) => pressed.run_or_alert(id, params),
                Some(crate::keymap::Shortcut::Dialog(name, params)) => pressed.open_dialog(name, params),
                Some(_) => panic!("{} is another shortcut", r.id),
                None => crate::ribbon::shortcut(&mut pressed, key, held),
            }
            assert!(state(&clicked) == state(&pressed), "{} {:?}", r.id, r.shortcut);
        }
    }

    /// Rows follow the app: only the text rows without a workbook or while a window has the
    /// keyboard, and ticks as things are switched.
    #[test]
    fn rows_are_greyed_and_ticked_as_the_app_is() {
        let mut app = app();
        for id in ["home.bold", "view.gridlines", "view.formulaBar"] {
            let before = row(&app, id).checked;
            assert!(before.is_some() && row(&app, id).enabled, "{id}");
            pick(&mut app, id);
            assert_ne!(row(&app, id).checked, before, "{id}");
        }
        pick(&mut app, r#"view.theme {"mode":"dark"}"#);
        assert_eq!(row(&app, r#"view.theme {"mode":"dark"}"#).checked, Some(true));

        app.open_dialog("about", json!({}));
        assert!(!row(&app, "home.bold").enabled);
        assert!(row(&app, "edit.copy").enabled, "the window's text can be copied");

        let none = SheetApp::new(Session::new(), Default::default());
        assert!(!row(&none, "home.bold").enabled && !row(&none, "file:save").enabled);
        assert!(row(&none, "file:open").enabled);
    }

    #[test]
    fn windows_and_recent_files_are_listed() {
        let mut app = app();
        assert!(row(&app, "recent:/books/My Sales.xlsx").enabled);
        pick(&mut app, "view.newWindow");
        let open = app.open_windows();
        assert_eq!(open.len(), 2);
        let other = open.iter().find(|w| !w.active).expect("the first window").window;
        pick(&mut app, &format!("window:{other}"));
        assert_eq!(row(&app, &format!("window:{other}")).checked, Some(true));
        pick(&mut app, "ribbon:insert.symbol");
        assert_eq!((app.ui.ribbon_tab.as_str(), app.ui.keytip_invoke_next), ("Insert", Some("insert.symbol")));
    }
}
