//! The macOS menu bar's menus, over the same commands as the ribbon and the File menu. Shown by
//! `krub-mac-menu`, whose first menu (About, Settings, Quit) and standard rows are the same in
//! every KrubOffice app; the desktop app installs it (`apps/wordcraft/src/main.rs`).
//!
//! A row's id is its command, with parameters after a space, or one of this module's own:
//! `file:<row>` and `export:<format>` (the File menu's), `recent:<path>`, `url:<page>`.
//!
//! The shortcut a row shows is its command's key now, Customize Keyboard's changes included: a key
//! given to another command leaves the row, or AppKit would still take it for the row's command
//! (⌘⌥V moved to Keep Text Only pasted twice: user report, 2026-12-03).

use krub_mac_menu::{self as mac, Bar, Entry, Item, Menu, Picked, Row, Source, command};
use serde_json::{Value, json};

use crate::dialogs::Dialog;
use crate::{WordApp, file_menu as file};

use Item::{Do, Fill, Line, Sub};

const EDIT: &[Item] = &[
    Do("Undo", "edit.undo"),
    Do("Redo", "edit.redo"),
    Line,
    Do("Cut", "edit.cut"),
    Do("Copy", "edit.copy"),
    Do("Paste", "edit.paste"),
    Do("Paste and Match Formatting", "edit.pasteText"),
    Do("Paste Special…", "edit.pasteSpecial"),
    Line,
    Do("Select All", "select.all"),
    Line,
    Do("Find…", "edit.find"),
    Do("Replace…", r#"ui.dialog {"name":"replace"}"#),
    Do("Go To…", "edit.goto"),
];

const VIEW: &[Item] = &[
    Do("Print Layout", "view.printLayout"),
    Do("Web Layout", "view.webLayout"),
    Do("Outline", "view.outline"),
    Do("Draft", "view.draft"),
    Do("Read Mode", "view.readMode"),
    Do("Focus", "view.focus"),
    Line,
    Do("Ruler", "view.ruler"),
    Do("Gridlines", "view.gridlines"),
    Do("Text Boundaries", "view.textBoundaries"),
    Do("Formatting Marks", "view.marks"),
    Line,
    Do("Navigation Pane", "view.navigationPane"),
    Do("Styles Pane", "view.stylesPane"),
    Do("Comments Pane", "view.commentsPane"),
    Do("Selection Pane", "ui.selectionPane"),
    Line,
    Do("Zoom…", r#"ui.dialog {"name":"zoom"}"#),
    Do("Zoom In", "view.zoomIn"),
    Do("Zoom Out", "view.zoomOut"),
    Do("Actual Size", "view.zoom100"),
    Do("One Page", "view.onePage"),
    Do("Page Width", "view.pageWidth"),
    Do("Multiple Pages", "view.multiplePages"),
    Do("Facing Pages with Cover", "view.bookPages"),
    Line,
    Sub(
        "Interface Theme",
        &[Do("System", r#"ui.theme {"value":"system"}"#), Do("Light", r#"ui.theme {"value":"light"}"#), Do("Dark", r#"ui.theme {"value":"dark"}"#)],
    ),
    Do("Dark Page", "view.darkMode"),
    Do("Enter Full Screen", "view.fullScreen"),
];

const INSERT: &[Item] = &[
    Do("Page Break", "insert.pageBreak"),
    Do("Section Break (Next Page)", r#"layout.break {"kind":"nextPage"}"#),
    Do("Rotate This Page", "ui.rotatePage"),
    Do("Blank Page", "insert.blankPage"),
    Do("Cover Page", "insert.coverPage"),
    Line,
    Do("Picture…", "insert.picture"),
    Sub(
        "Shapes",
        &[
            Do("Line", r#"insert.shape {"kind":"line"}"#),
            Do("Arrow", r#"insert.shape {"kind":"straightConnector","arrow":"end"}"#),
            Do("Rectangle", r#"insert.shape {"kind":"rectangle"}"#),
            Do("Rounded Rectangle", r#"insert.shape {"kind":"roundedRectangle"}"#),
            Do("Oval", r#"insert.shape {"kind":"ellipse"}"#),
            Do("Triangle", r#"insert.shape {"kind":"triangle"}"#),
            Do("Diamond", r#"insert.shape {"kind":"diamond"}"#),
            Do("Star", r#"insert.shape {"kind":"star"}"#),
            Do("Heart", r#"insert.shape {"kind":"heart"}"#),
        ],
    ),
    Do("Icons", "insert.icon"),
    Do("Chart", "insert.chart"),
    Do("Diagram", "insert.smartArt"),
    Do("Text Box", "insert.textBox"),
    Line,
    Do("Link…", r#"ui.dialog {"name":"link"}"#),
    Do("Bookmark…", r#"ui.dialog {"name":"bookmark"}"#),
    Do("QR Code", "ui.qrCode"),
    Line,
    Do("Header", r#"insert.header {"preset":"blank"}"#),
    Do("Footer", r#"insert.footer {"preset":"blank"}"#),
    Sub(
        "Page Number",
        &[
            Do("Top of Page", r#"insert.pageNumber {"position":"top","align":"right"}"#),
            Do("Bottom of Page", r#"insert.pageNumber {"position":"bottom","align":"center"}"#),
            Do("Page X of Y", r#"insert.pageNumber {"position":"bottom","format":"x of y"}"#),
            Line,
            Do("Page Number Position…", r#"ui.dialog {"name":"pageNumberPosition"}"#),
        ],
    ),
    Do("Watermark…", r#"ui.dialog {"name":"watermark"}"#),
    Do("Stamp", "ui.stampPane"),
    Line,
    Do("Date & Time…", "insert.dateTime"),
    Do("Symbol…", "insert.symbol"),
    Do("Equation", "insert.equation"),
];

const FORMAT: &[Item] = &[
    Do("Font…", "format.fontDialog"),
    Do("Paragraph…", "para.dialog"),
    Do("Bullets and Numbering…", "list.define"),
    Do("Borders and Shading…", "para.borders"),
    Do("Columns…", r#"ui.dialog {"name":"columns"}"#),
    Line,
    Do("Bold", "format.bold"),
    Do("Italic", "format.italic"),
    Do("Underline", "format.underline"),
    Do("Strikethrough", "format.strikethrough"),
    Do("Increase Font Size", "format.growFont"),
    Do("Decrease Font Size", "format.shrinkFont"),
    Do("Thai Digits", r#"format.thaiDigits {"mode":"thai"}"#),
    Do("Arabic Digits", "format.arabicDigits"),
    Line,
    Do("Align Left", "para.alignLeft"),
    Do("Center", "para.alignCenter"),
    Do("Align Right", "para.alignRight"),
    Do("Justify", "para.justify"),
    Do("Thai Distribution", "para.thaiDistribute"),
    Sub("Line Spacing", &[Do("Single Spacing", "para.single"), Do("1.5 Lines", "para.oneAndHalf"), Do("Double Spacing", "para.double")]),
    Line,
    Do("Format Painter", "edit.formatPainter"),
    Do("Clear Formatting", "format.clear"),
    Line,
    Sub(
        "Arrange",
        &[
            Do("Bring to Front", "arrange.bringToFront"),
            Do("Bring Forward", "arrange.bringForward"),
            Do("Send Backward", "arrange.sendBackward"),
            Do("Send to Back", "arrange.sendToBack"),
            Line,
            Do("Group", "arrange.group"),
            Do("Ungroup", "arrange.ungroup"),
        ],
    ),
];

const TABLE: &[Item] = &[
    Do("Insert Table…", r#"ui.dialog {"name":"insertTable"}"#),
    Do("Draw Table", "table.draw"),
    Do("Convert Text to Table…", "table.fromText"),
    Line,
    Sub(
        "Insert",
        &[
            Do("Row Above", "table.insertRowAbove"),
            Do("Row Below", "table.insertRowBelow"),
            Do("Column to the Left", "table.insertColumnLeft"),
            Do("Column to the Right", "table.insertColumnRight"),
        ],
    ),
    Sub("Delete", &[Do("Delete Rows", "table.deleteRow"), Do("Delete Columns", "table.deleteColumn"), Do("Delete Table", "table.deleteTable")]),
    Do("Select Table", "table.selectTable"),
    Line,
    Do("Merge Cells", "table.merge"),
    Do("Split Cells", "table.split"),
    Do("Split Table", "table.splitTable"),
    Line,
    Do("Distribute Rows", "table.distributeRows"),
    Do("Distribute Columns", "table.distributeColumns"),
    Do("Sort…", "table.sort"),
    Do("Repeat Header Rows", "table.repeatHeader"),
    Do("View Gridlines", "table.viewGridlines"),
    Line,
    Do("Table Properties…", "table.properties"),
];

const REFERENCES: &[Item] = &[
    Do("Table of Contents", "references.toc"),
    Do("Manage Table of Contents", "ui.listsPane"),
    Do("Update All", "references.updateLists"),
    Line,
    Do("Insert Footnote", "references.footnote"),
    Do("Insert Endnote", "references.endnote"),
    Line,
    Do("Insert Caption", "references.caption"),
    Do("Insert Table of Figures", "references.tableOfFigures"),
    Do("Cross-reference…", "insert.crossReference"),
    Line,
    Sub("Insert Citation", &[Fill("sources"), Do("Add New Source…", r#"ui.dialog {"name":"createSource"}"#)]),
    Do("Manage Sources", "references.sources"),
    Do("Bibliography", "references.bibliography"),
];

const REVIEW: &[Item] = &[
    Do("Track Changes", "review.trackChanges"),
    Do("Next Change", "review.nextChange"),
    Do("Previous Change", "review.previousChange"),
    Do("Accept This Change", "review.accept"),
    Do("Accept All Changes", "review.acceptAll"),
    Do("Reject Change", "review.reject"),
    Do("Reject All Changes", "review.rejectAll"),
    Line,
    Do("New Comment", "review.newComment"),
    Do("Next Comment", "review.nextComment"),
    Do("Previous Comment", "review.previousComment"),
    Do("Delete Comment", "review.deleteComment"),
    Line,
    Do("Compare…", "review.compare"),
];

const TOOLS: &[Item] = &[
    Do("Spelling & Grammar", "review.spelling"),
    Do("Thesaurus", "review.thesaurus"),
    Do("Word Count", "review.wordCount"),
    Do("Language…", "review.language"),
    Line,
    Do("AutoCorrect Options…", "tools.autocorrect"),
    Do("Customize Keyboard…", r#"ui.dialog {"name":"customizeKeyboard"}"#),
    Do("Restrict Editing", "review.restrict"),
    Do("Check Accessibility", "file.accessibility"),
];

const WINDOW: &[Item] = &[Do("New Window", "view.newWindow"), Fill("document")];

const HELP: &[Item] = &[
    Do("Search commands…", r#"ui.dialog {"name":"commands"}"#),
    Line,
    Do("Report a Problem", "url:https://bugs.kruboffice.app/"),
    Do("Suggest an Idea", "url:https://ideas.kruboffice.app/"),
    Do("KrubOffice Website", "url:https://kruboffice.app/"),
];

const MENUS: [(&str, &[Item]); 9] = [
    ("File", &[Fill("file")]),
    ("Edit", EDIT),
    ("View", VIEW),
    ("Insert", INSERT),
    ("Format", FORMAT),
    ("Table", TABLE),
    ("References", REFERENCES),
    ("Review", REVIEW),
    ("Tools", TOOLS),
];

/// The menus as the app is now.
pub fn bar(app: &mut WordApp) -> Bar {
    let text = app.session.run("format.state", &json!({})).unwrap_or_default();
    // A window over the document has the keyboard. Find works beside the document.
    let busy = app.dialog.as_ref().is_some_and(|d| !matches!(d, Dialog::Find { .. }));
    let now = Now { app, text, busy };
    let menus = MENUS.iter().map(|(title, items)| Menu { title: now.label(title), entries: mac::entries(&now, items) }).collect();
    Bar {
        app: now.label("KhianKrub"),
        thai: crate::i18n::current().code() == "th",
        updates: now.app.services.latest_release.is_some(),
        menus,
        window: mac::entries(&now, WINDOW),
        help: mac::entries(&now, HELP),
    }
}

struct Now<'a> {
    app: &'a WordApp,
    /// `format.state` of the selected text.
    text: Value,
    busy: bool,
}

impl Now<'_> {
    fn enabled(&self, id: &str) -> bool {
        let (cmd, _) = command(id);
        // What has the keyboard, a text field too, answers these.
        if matches!(cmd, "edit.cut" | "edit.copy" | "edit.paste" | "edit.undo" | "edit.redo" | "select.all") || cmd.starts_with("url:") {
            return true;
        }
        if self.busy {
            return false;
        }
        match cmd.split_once(':') {
            Some(("file", "blank" | "new" | "open" | "recover")) | Some(("recent", _)) => true,
            Some(_) => self.app.has_document(),
            None => crate::widgets::enabled(self.app, cmd),
        }
    }

    fn checked(&self, id: &str) -> Option<bool> {
        use wordcraft_layout::ViewMode;
        let v = &self.app.session.view;
        let mode = |m: ViewMode| v.mode == m && !v.read_mode && !v.focus_mode;
        let text = |k: &str| self.text.get(k).and_then(Value::as_bool).unwrap_or(false);
        let theme = |a: &str| self.app.ui.theme.code() == a;
        Some(match id {
            "view.printLayout" => mode(ViewMode::Print),
            "view.webLayout" => mode(ViewMode::Web),
            "view.outline" => mode(ViewMode::Outline),
            "view.draft" => mode(ViewMode::Draft),
            "view.readMode" => v.read_mode,
            "view.focus" => v.focus_mode,
            "view.ruler" => v.ruler,
            "view.gridlines" => v.gridlines,
            "view.textBoundaries" => v.text_boundaries,
            "view.marks" => v.marks,
            "view.navigationPane" => v.nav_pane,
            "view.stylesPane" => v.styles_pane,
            "view.commentsPane" => v.comments_pane,
            "ui.selectionPane" => self.app.selection_pane,
            "ui.stampPane" => self.app.stamp_pane,
            "ui.listsPane" => self.app.lists_pane.open,
            "view.onePage" => v.fit == "onePage",
            "view.pageWidth" => v.fit == "pageWidth",
            "view.multiplePages" => v.multi_page && !v.book_pages,
            "view.bookPages" => v.multi_page && v.book_pages,
            "view.darkMode" => v.dark_mode,
            "view.fullScreen" => v.full_screen,
            r#"ui.theme {"value":"system"}"# => theme("system"),
            r#"ui.theme {"value":"light"}"# => theme("light"),
            r#"ui.theme {"value":"dark"}"# => theme("dark"),
            "format.bold" => text("bold"),
            "format.italic" => text("italic"),
            "format.underline" => text("underline"),
            "format.strikethrough" => text("strike"),
            "table.viewGridlines" => v.table_gridlines,
            "review.trackChanges" => self.app.session.doc.settings.track_changes,
            _ => return None,
        })
    }

    /// The command's first key now that the menu can stand for.
    fn keys(&self, id: &str) -> Option<String> {
        let command = match id {
            r#"ui.dialog {"name":"link"}"# => "insert.link",
            r#"ui.dialog {"name":"replace"}"# => "edit.replace",
            id => id,
        };
        let session = &self.app.session;
        session.keymap.keys_for(&session.registry, command).into_iter().find(|k| mac::parse_shortcut(k).is_some())
    }

    fn plain(&self, label: impl Into<String>, id: String) -> Entry {
        let on = self.enabled(&id);
        Row::new(id, label).enabled(on).into()
    }

    /// The File menu's rows, without those of the first menu and Help.
    fn file(&self) -> Vec<Entry> {
        let mut out: Vec<Entry> = Vec::new();
        for group in file::groups(false, false) {
            let rows: Vec<Entry> = group
                .into_iter()
                .filter(|id| !matches!(*id, "settings" | "commands" | "update" | "about"))
                .flat_map(|id| {
                    let (_, label, command) = file::item(id, false);
                    let row = match id {
                        "recent" => return vec![Entry::Sub(label.into(), self.recent())],
                        "export" => return vec![Entry::Sub(label.into(), self.export())],
                        _ => format!("file:{id}"),
                    };
                    let on = self.enabled(&row);
                    let row = Row::new(row, label).shortcut(self.keys(command)).enabled(on).into();
                    match id {
                        "print" => vec![self.plain(tl!("Page Setup…"), r#"ui.dialog {"name":"pageSetup"}"#.into()), row],
                        _ => vec![row],
                    }
                })
                .collect();
            if !rows.is_empty() && !out.is_empty() {
                out.push(Entry::Line);
            }
            out.extend(rows);
        }
        out
    }

    fn recent(&self) -> Vec<Entry> {
        let recent = file::recent(self.app);
        if self.busy || recent.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<Entry> =
            recent.iter().map(|path| self.plain(krub_icons::file_menu::shorten(&file::file_name(path), 44), format!("recent:{path}"))).collect();
        out.push(Entry::Line);
        out.push(self.plain(tl!("All recent documents…"), "recent:".into()));
        out
    }

    fn export(&self) -> Vec<Entry> {
        if !self.enabled("file:export") {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut group = None;
        for f in &crate::print_page::FORMATS {
            if group.replace(f.group).is_some_and(|before| before != f.group) {
                out.push(Entry::Line);
            }
            out.push(self.plain(format!("{} ({})", tl!(f.name), f.suffix), format!("export:{}", f.ext)));
        }
        out
    }

    /// The document's sources to cite.
    fn sources(&self) -> Vec<Entry> {
        let sources = &self.app.session.doc.sources;
        let mut out: Vec<Entry> = sources
            .iter()
            .map(|s| self.plain(format!("{} — {}", s.author, s.title), format!("references.citation {}", json!({"tag": s.tag}))))
            .collect();
        if !out.is_empty() {
            out.push(Entry::Line);
        }
        out
    }
}

impl Source for Now<'_> {
    fn label(&self, english: &str) -> String {
        tl!(english).to_string()
    }

    fn row(&self, label: String, id: &str, keys: Option<&str>) -> Row {
        let keys = keys.map(str::to_string).or_else(|| self.keys(id));
        let row = Row::new(id, label).shortcut(keys).enabled(self.enabled(id)).checked(self.checked(id));
        match id {
            // The clipboard's own events, for what has the keyboard.
            "edit.cut" | "edit.copy" | "edit.paste" => row.as_row(),
            // What these keys do depends on what has the keyboard: a text field or the document.
            "edit.undo" | "edit.redo" | "select.all" => row.as_key(),
            _ => row,
        }
    }

    fn fill(&self, name: &str) -> Vec<Entry> {
        match name {
            "file" => self.file(),
            "sources" => self.sources(),
            // A window holds one document (the other windows are apps of their own).
            "document" if self.app.has_document() => {
                vec![Entry::Line, Row::new("document", self.app.title_stem()).enabled(!self.busy).checked(Some(true)).into()]
            }
            _ => Vec::new(),
        }
    }
}

/// Does what was chosen in the menu bar. The clipboard's events come back, for the window's input.
pub fn act(app: &mut WordApp, ctx: &egui::Context, picked: Picked, keys: &mut mac::Keys) -> Vec<egui::Event> {
    let id = match picked {
        Picked::Key(key, held) => {
            keys.press(egui::ViewportId::ROOT, key, held);
            return Vec::new();
        }
        Picked::Row(id) => id,
    };
    if let Some((kind, what)) = id.split_once(':').filter(|(kind, _)| !kind.contains([' ', '.'])) {
        match kind {
            "file" => file::act(app, what),
            "export" => app.export_dialog(what),
            "recent" if what.is_empty() => crate::file_panel::show_page(app, "open"),
            "recent" => run(app, "file.open", json!({"path": what})),
            "url" => app.canvas.open_url = Some(what.to_string()),
            _ => {}
        }
        return Vec::new();
    }
    match id.as_str() {
        mac::ABOUT => file::act(app, "about"),
        mac::SETTINGS => file::act(app, "settings"),
        mac::UPDATES => file::act(app, "update"),
        // Asks about unsaved changes first, as the window's close button does.
        mac::QUIT => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        "document" => ctx.send_viewport_cmd(egui::ViewportCommand::Focus),
        "edit.cut" => return vec![egui::Event::Cut],
        "edit.copy" => return vec![egui::Event::Copy],
        "edit.paste" => {
            // As ⌘V arrives: the clipboard's text, if any, then the key's release, on which the app
            // pastes a picture when there was no text.
            let text = app.services.clipboard_text.as_ref().and_then(|f| f()).filter(|t| !t.is_empty());
            let modifiers = egui::Modifiers { mac_cmd: true, command: true, ..Default::default() };
            let key = egui::Key::V;
            let release = egui::Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers };
            return text.map(egui::Event::Paste).into_iter().chain([release]).collect();
        }
        _ => {
            let (cmd, params) = command(&id);
            run(app, cmd, serde_json::from_str(params).unwrap_or_default());
        }
    }
    Vec::new()
}

fn run(app: &mut WordApp, id: &str, params: Value) {
    if let Err(e) = app.run(id, params) {
        app.status(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;
    use wordcraft_engine::Session;

    fn app() -> WordApp {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), Services::default());
        app.ui.recent = vec!["/docs/My Letter.docx".into()];
        app
    }

    fn find(app: &mut WordApp, id: &str) -> Option<Row> {
        bar(app).rows().into_iter().find(|r| r.id == id).cloned()
    }

    fn row(app: &mut WordApp, id: &str) -> Row {
        find(app, id).unwrap_or_else(|| panic!("no row {id}"))
    }

    fn pick(app: &mut WordApp, id: &str) -> Vec<egui::Event> {
        act(app, &egui::Context::default(), Picked::Row(id.into()), &mut mac::Keys::default())
    }

    /// Every row the constants write, with its label.
    fn written() -> Vec<(&'static str, Option<&'static str>)> {
        fn walk(items: &[Item], out: &mut Vec<(&'static str, Option<&'static str>)>) {
            for i in items {
                match *i {
                    Do(label, id) | Item::Key(label, id, _) => out.push((label, Some(id))),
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
        assert_eq!(bar(&mut app()).problems(), Vec::<String>::new());
        let th = crate::i18n::Lang::from_code("th").expect("Thai");
        let missing: Vec<_> = written().into_iter().map(|w| w.0).filter(|l| !crate::i18n::has(th, l)).collect();
        assert_eq!(missing, Vec::<&str>::new(), "add to th.tsv");
    }

    /// Every row names a command or a dialog the app has.
    #[test]
    fn every_row_does_something() {
        for id in written().into_iter().filter_map(|w| w.1).filter(|id| !id.starts_with("url:")) {
            let mut app = app();
            let (cmd, params) = command(id);
            let params: Value = serde_json::from_str(params).expect(id);
            assert!(cmd.starts_with("ui.") || app.session.registry.get(cmd).is_some(), "{id}: no such command");
            if cmd == "ui.dialog" {
                assert!(app.run(cmd, params).is_ok() && app.dialog.is_some(), "{id}: no dialog");
            }
        }
    }

    /// Keep Text Only moved to ⌘⌥V in Customize Keyboard: Paste Special's row leaves it.
    #[test]
    fn shortcuts_follow_customize_keyboard() {
        let mut app = app();
        let key = |app: &mut WordApp, id: &str| row(app, id).shortcut.as_deref().and_then(mac::parse_shortcut);
        let special = key(&mut app, "edit.pasteSpecial");
        assert!(special.is_some() && special != key(&mut app, "edit.pasteText"));
        let registry = app.session.registry.clone();
        app.session.keymap.assign(&registry, "edit.pasteText", "Mod+Alt+V").unwrap();
        app.session.keymap.remove(&registry, "edit.pasteText", "Mod+Shift+V").unwrap();
        assert_eq!(key(&mut app, "edit.pasteText"), special);
        assert_eq!(key(&mut app, "edit.pasteSpecial"), None);
        assert_eq!(bar(&mut app).problems(), Vec::<String>::new());
    }

    /// Rows follow the app: table rows only in a table, only the text rows while a window has the
    /// keyboard, and ticks as things are switched.
    #[test]
    fn rows_are_greyed_and_ticked_as_the_app_is() {
        let mut app = app();
        assert!(!row(&mut app, "table.merge").enabled, "not in a table");
        app.run("insert.table", json!({"rows": 2, "cols": 2})).unwrap();
        assert!(row(&mut app, "table.merge").enabled);
        for id in ["view.ruler", "review.trackChanges", "format.bold", "ui.stampPane", "view.bookPages"] {
            let before = row(&mut app, id).checked;
            pick(&mut app, id);
            assert!(before.is_some());
            assert_ne!(row(&mut app, id).checked, before, "{id}");
        }
        pick(&mut app, r#"ui.dialog {"name":"zoom"}"#);
        assert!(app.dialog.is_some() && !row(&mut app, "format.bold").enabled);
        assert!(row(&mut app, "edit.copy").enabled, "the window's text can be copied");
    }

    #[test]
    fn choosing_a_file_row_or_paste_does_it() {
        let mut app = app();
        assert!(row(&mut app, "recent:/docs/My Letter.docx").enabled);
        pick(&mut app, "file:print");
        assert_eq!((app.ui.backstage, app.ui.backstage_page.as_str()), (true, "print"));
        // Text comes with ⌘V's own events: the text, then the release a picture is pasted on.
        app.services.clipboard_text = Some(Box::new(|| Some("สวัสดี".into())));
        let events = pick(&mut app, "edit.paste");
        assert!(matches!(&events[..], [egui::Event::Paste(t), egui::Event::Key { key: egui::Key::V, pressed: false, .. }] if t == "สวัสดี"));
    }
}
