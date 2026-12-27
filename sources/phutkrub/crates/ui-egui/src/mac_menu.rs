//! The macOS menu bar's menus, over the same commands as the ribbon and the File menu. Shown by
//! `krub-mac-menu`, whose first menu (About, Settings, Quit) and standard rows are the same in
//! every KrubOffice app; the desktop app installs it (`apps/deckcraft/src/main.rs`).
//!
//! A row's id is its command, with parameters after a space, or one of this module's own:
//! `file:<row>` and `export:<format>` (the File menu's), `recent:<path>`, `doc:<uid>`,
//! `tool:<shape>`, `gallery:<name>`, `url:<page>`.

use deckcraft_engine::{Target, ToolKind};
use krub_mac_menu::{self as mac, Bar, Entry, Item, Menu, Picked, Row, Source, command};
use serde_json::Value;

use crate::backstage::menu as file;
use crate::{SlideApp, UI_COMMANDS, ViewMode, theme};

use Item::{Do, Fill, Key, Line, Sub};

const EDIT: &[Item] = &[
    Do("Undo", "edit.undo"),
    Do("Redo", "edit.redo"),
    Line,
    Do("Cut", "edit.cut"),
    Do("Copy", "edit.copy"),
    Do("Paste", "edit.paste"),
    Do("Paste and Match Formatting", "edit.pasteText"),
    Do("Paste Special…", "app.pasteSpecial"),
    Line,
    Do("Duplicate", "edit.duplicate"),
    Do("Delete", "edit.delete"),
    Do("Select All", "edit.selectAll"),
    Line,
    Do("Find…", "app.find"),
    Do("Replace…", "app.replace"),
    Do("Replace Fonts", r#"app.dialog {"id":"replaceFonts"}"#),
];

const VIEW: &[Item] = &[
    Do("Normal", "view.normal"),
    Do("Outline View", "view.outline"),
    Do("Slide Sorter", "view.sorter"),
    Do("Notes Page", "view.notesPage"),
    Do("Reading View", "view.reading"),
    Line,
    Do("Slide Master", "view.slideMaster"),
    Do("Handout Master", "view.handoutMaster"),
    Do("Notes Master", "view.notesMaster"),
    Line,
    Do("Ruler", "view.ruler"),
    Do("Gridlines", "view.gridlines"),
    Do("Guides", "view.guides"),
    Do("Grid Options…", "view.gridOptions"),
    Line,
    Do("Notes", "view.notes"),
    Do("Comments", r#"view.pane {"pane":"comments","toggle":true}"#),
    Do("Selection Pane", r#"view.pane {"pane":"selection","toggle":true}"#),
    Line,
    Do("Zoom In", "view.zoomIn"),
    Do("Zoom Out", "view.zoomOut"),
    Do("Fit to Window", "view.fit"),
    Do("Zoom…", "view.zoomDialog"),
    Line,
    Do("Dark Mode", "view.dark"),
    Do("Grayscale", "view.grayscale"),
    Do("Collapse the Ribbon", "view.collapseRibbon"),
];

const INSERT: &[Item] = &[
    Do("Picture from File…", "app.insertPictureDialog"),
    Do("Photo Album…", "insert.photoAlbum"),
    Line,
    Do("Text Box", "insert.textBox"),
    Sub("Shapes", &[Fill("shapes"), Line, Do("All Shapes…", "gallery:shapes")]),
    Do("Icons…", "gallery:icons"),
    Do("Table…", r#"app.dialog {"id":"table"}"#),
    Sub("Chart", &[Fill("charts")]),
    Do("Diagram…", r#"app.dialog {"id":"smartart"}"#),
    Sub("Decorative Text", &[Fill("wordArt")]),
    Line,
    Do("Video from File…", "app.insertVideoDialog"),
    Do("Audio from File…", "app.insertAudioDialog"),
    Line,
    Key("Link…", r#"app.dialog {"id":"hyperlink"}"#, "Cmd+K"),
    Do("QR Code…", r#"app.dialog {"id":"qrCode"}"#),
    Line,
    Do("Header and Footer…", r#"app.dialog {"id":"headerFooter"}"#),
    Do("Date & Time", "insert.dateTime"),
    Do("Slide Number", "insert.slideNumber"),
    Do("Equation…", r#"app.dialog {"id":"equation"}"#),
    Do("Symbol…", r#"app.dialog {"id":"symbol"}"#),
    Line,
    Do("New Comment", r#"app.dialog {"id":"comment"}"#),
];

const FORMAT: &[Item] = &[
    Do("Font…", "format.fontDialog"),
    Do("Paragraph…", "format.paragraphDialog"),
    Do("Bullets and Numbering…", r#"app.dialog {"id":"bullets"}"#),
    Line,
    Do("Bold", "format.bold"),
    Do("Italic", "format.italic"),
    Do("Underline", "format.underline"),
    Do("Strikethrough", "format.strikethrough"),
    Do("Increase Font Size", "format.grow"),
    Do("Decrease Font Size", "format.shrink"),
    Line,
    Do("Align Left", "format.alignLeft"),
    Do("Center", "format.alignCenter"),
    Do("Align Right", "format.alignRight"),
    Do("Justify", "format.justify"),
    Do("Thai Distribution", "format.thaiDistribute"),
    Line,
    Do("Bullets", "format.bullets"),
    Do("Numbering", "format.numbering"),
    Line,
    Do("Copy Formatting", "format.painter"),
    Do("Clear All Formatting", "format.clear"),
    Line,
    Do("Slide Background", r#"view.pane {"pane":"background"}"#),
    Sub("Themes", &[Fill("themes"), Line, Do("Browse for Themes…", "app.browseThemeDialog")]),
    Do("Slide Size…", r#"app.dialog {"id":"slideSize"}"#),
];

const SLIDE: &[Item] = &[
    Do("New Slide", "slide.new"),
    Sub("New Slide with Layout", &[Fill("slide.new")]),
    Do("Duplicate Slide", "slide.duplicate"),
    Do("Delete Slide", "slide.delete"),
    Do("Hide Slide", "slide.hide"),
    Line,
    Sub("Layout", &[Fill("slide.layout")]),
    Do("Reset", "slide.reset"),
    Line,
    Do("Add Section", "section.add"),
    Do("Remove All Sections", "section.removeAll"),
    Do("Reuse Slides…", "app.reuseSlidesDialog"),
    Line,
    Do("Transitions", r#"view.tab {"tab":"Transitions"}"#),
    Do("Animation Pane", r#"view.pane {"pane":"animation"}"#),
];

const ARRANGE: &[Item] = &[
    Do("Bring to Front", "arrange.bringToFront"),
    Do("Bring Forward", "arrange.bringForward"),
    Do("Send Backward", "arrange.sendBackward"),
    Do("Send to Back", "arrange.sendToBack"),
    Line,
    Do("Group", "arrange.group"),
    Do("Ungroup", "arrange.ungroup"),
    Do("Regroup", "arrange.regroup"),
    Line,
    Sub(
        "Align",
        &[
            Do("Align Left", r#"arrange.align {"edge":"left"}"#),
            Do("Align Center", r#"arrange.align {"edge":"center"}"#),
            Do("Align Right", r#"arrange.align {"edge":"right"}"#),
            Line,
            Do("Align Top", r#"arrange.align {"edge":"top"}"#),
            Do("Align Middle", r#"arrange.align {"edge":"middle"}"#),
            Do("Align Bottom", r#"arrange.align {"edge":"bottom"}"#),
        ],
    ),
    Sub(
        "Distribute",
        &[
            Do("Distribute Horizontally", r#"arrange.distribute {"dir":"horizontal"}"#),
            Do("Distribute Vertically", r#"arrange.distribute {"dir":"vertical"}"#),
        ],
    ),
    Sub(
        "Rotate",
        &[
            Do("Rotate Right 90°", "arrange.rotateRight"),
            Do("Rotate Left 90°", "arrange.rotateLeft"),
            Do("Flip Vertical", "arrange.flipVertical"),
            Do("Flip Horizontal", "arrange.flipHorizontal"),
        ],
    ),
    Line,
    Do("Size and Position…", "shape.sizePosition"),
];

const SHOW: &[Item] = &[
    Do("Play from Start", "show.fromStart"),
    Do("Play from Current Slide", "show.fromCurrent"),
    Line,
    Do("Presenter View", "show.presenter"),
    Do("Custom Slide Show…", r#"app.dialog {"id":"customShow"}"#),
    Do("Set Up Slide Show…", r#"app.dialog {"id":"setupShow"}"#),
];

const TOOLS: &[Item] = &[
    Do("Spelling…", r#"app.dialog {"id":"spelling"}"#),
    Do("Thesaurus", "review.thesaurusPane"),
    Do("Language…", r#"app.dialog {"id":"language"}"#),
    Do("AutoCorrect…", r#"app.dialog {"id":"autocorrect"}"#),
    Line,
    Do("Previous Comment", "comment.prev"),
    Do("Next Comment", "comment.next"),
    Do("Compare…", "app.compareDialog"),
    Line,
    Do("Check Accessibility…", r#"app.dialog {"id":"accessibility"}"#),
    Do("Compress All Pictures", r#"picture.compress {"all":true}"#),
];

const WINDOW: &[Item] = &[Do("New Window", "view.newWindow"), Fill("documents")];

const HELP: &[Item] = &[
    Do("Search commands…", "app.palette"),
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
    ("Slide", SLIDE),
    ("Arrange", ARRANGE),
    ("Slide Show", SHOW),
    ("Tools", TOOLS),
];

/// The shapes drawn most; the gallery has the rest.
const SHAPES: [(&str, &str); 12] = [
    ("Line", "line"),
    ("Arrow", "lineArrow"),
    ("Rectangle", "rect"),
    ("Rectangle: Rounded Corners", "roundRect"),
    ("Oval", "ellipse"),
    ("Isosceles Triangle", "triangle"),
    ("Diamond", "diamond"),
    ("Arrow: Right", "rightArrow"),
    ("Star: 5 Points", "star5"),
    ("Heart", "heart"),
    ("Cloud", "cloud"),
    ("Speech Bubble: Oval", "wedgeEllipseCallout"),
];

/// Commands about the app, which need no presentation.
const ALWAYS: [&str; 6] = ["file:blank", "file:new", "file:open", "file:recover", "app.palette", "view.dark"];

/// The menus as the app is now.
pub fn bar(app: &mut SlideApp) -> Bar {
    crate::i18n::set_current(crate::i18n::Lang::from_pref(&app.ui.language));
    let text = crate::ribbon::fmt_state(app);
    let now = Now {
        // A window over the slide has the keyboard, and a show fills the screen: only the text
        // rows stay, for the window's fields.
        busy: app.dialog.as_ref().is_some_and(|d| d.modal()) || app.palette.is_some() || app.show.is_some(),
        app,
        text,
    };
    let menus = MENUS.iter().map(|(title, items)| Menu { title: now.label(title), entries: mac::entries(&now, items) }).collect();
    Bar {
        app: now.label("PhutKrub"),
        thai: crate::i18n::Lang::from_pref(&now.app.ui.language).is_thai(),
        updates: true,
        menus,
        window: mac::entries(&now, WINDOW),
        help: mac::entries(&now, HELP),
    }
}

struct Now<'a> {
    app: &'a SlideApp,
    /// `format.state` of the selected text.
    text: Value,
    busy: bool,
}

impl Now<'_> {
    fn enabled(&self, id: &str) -> bool {
        let (cmd, _) = command(id);
        // What has the keyboard, a text field too, answers these.
        if matches!(cmd, "edit.cut" | "edit.copy" | "edit.paste" | "edit.undo" | "edit.redo" | "edit.selectAll") {
            return self.app.show.is_none();
        }
        if cmd.starts_with("url:") {
            return true;
        }
        if self.busy {
            return false;
        }
        let open = self.app.session.active().is_some();
        // ⌘D copies the slide when no object is selected.
        if cmd == "edit.duplicate" {
            return open;
        }
        if deckcraft_engine::find_command(cmd).is_some() {
            return crate::ribbon::enabled(self.app, cmd);
        }
        open || ALWAYS.contains(&cmd) || cmd.starts_with("recent:")
    }

    fn checked(&self, id: &str) -> Option<bool> {
        let ui = &self.app.ui;
        let doc = self.app.session.active();
        let text = |k: &str| self.text.get(k).and_then(Value::as_bool).unwrap_or(false);
        let align = |a: &str| self.text.get("align").and_then(Value::as_str) == Some(a);
        let master = |t: fn(&Target) -> bool| doc.is_some_and(|d| t(&d.selection.target));
        let pane = |p: &str| ui.pane.as_deref() == Some(p);
        Some(match id {
            "view.normal" => ui.view == ViewMode::Normal,
            "view.outline" => ui.view == ViewMode::Outline,
            "view.sorter" => ui.view == ViewMode::Sorter,
            "view.notesPage" => ui.view == ViewMode::NotesPage,
            "view.slideMaster" => master(|t| !matches!(t, Target::Slides | Target::Handout | Target::NotesMaster)),
            "view.handoutMaster" => master(|t| *t == Target::Handout),
            "view.notesMaster" => master(|t| *t == Target::NotesMaster),
            "view.ruler" => ui.ruler,
            "view.gridlines" => ui.gridlines,
            "view.guides" => ui.guides,
            "view.notes" => ui.notes,
            "view.dark" => ui.brightness == theme::Brightness::Dark,
            "view.grayscale" => ui.grayscale,
            "view.collapseRibbon" => ui.ribbon_collapsed,
            "view.newWindow" => self.app.doc_window.is_some(),
            "show.presenter" => ui.presenter_view,
            "slide.hide" => doc.and_then(|d| d.current_slide()).is_some_and(|s| s.hidden),
            "format.bold" => text("bold"),
            "format.italic" => text("italic"),
            "format.underline" => text("underline"),
            "format.strikethrough" => text("strike"),
            "format.bullets" => text("bullets"),
            "format.numbering" => text("numbering"),
            "format.painter" => self.app.session.painter.is_some(),
            "format.alignLeft" => align("l"),
            "format.alignCenter" => align("ctr"),
            "format.alignRight" => align("r"),
            "format.justify" => align("just"),
            "format.thaiDistribute" => align("thaiDist"),
            r#"view.pane {"pane":"comments","toggle":true}"# => pane("comments"),
            r#"view.pane {"pane":"selection","toggle":true}"# => pane("selection"),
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
                .filter(|id| !matches!(*id, "settings" | "commands" | "update" | "about"))
                .map(|id| {
                    let label = tl!(file::label(id));
                    match id {
                        "recent" => Entry::Sub(label.into(), self.recent()),
                        "export" => Entry::Sub(label.into(), self.export()),
                        _ => {
                            let keys = match id {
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
                            Row::new(id, label).shortcut(keys).enabled(on).into()
                        }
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
        if self.busy {
            return Vec::new();
        }
        let recent = &self.app.ui.recent;
        let mut out: Vec<Entry> = recent
            .iter()
            .take(file::RECENT)
            .map(|path| self.plain(krub_icons::file_menu::shorten(&crate::backstage::split_path(path).0, 44), format!("recent:{path}")))
            .collect();
        if !out.is_empty() {
            out.push(Entry::Line);
            out.push(self.plain(tl!("All recent presentations…"), "recent:".into()));
        }
        out
    }

    fn export(&self) -> Vec<Entry> {
        if !self.enabled("file:export") {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (format, label, ending) in file::EXPORTS {
            out.push(self.plain(format!("{} ({ending})", tl!(label)), format!("export:{format}")));
        }
        out.push(Entry::Line);
        out.push(self.plain(tl!("Export options…"), "export:".into()));
        out
    }

    /// The layouts, for `slide.new` or `slide.layout`.
    fn layouts(&self, cmd: &str) -> Vec<Entry> {
        let master = self.app.session.active().filter(|_| self.enabled(cmd)).and_then(|d| d.doc.masters.first());
        let layouts = master.map(|m| m.layouts.as_slice()).unwrap_or_default();
        layouts.iter().map(|l| self.plain(tl!(&l.name), format!(r#"{cmd} {{"layout":{}}}"#, l.id.0))).collect()
    }
}

impl Source for Now<'_> {
    fn label(&self, english: &str) -> String {
        tl!(english).to_string()
    }

    fn row(&self, label: String, id: &str, keys: Option<&str>) -> Row {
        let own = || match deckcraft_engine::find_command(id) {
            Some(c) => c.shortcut,
            None => UI_COMMANDS.iter().find(|c| c.0 == id).and_then(|c| c.2),
        };
        let row = Row::new(id, label).shortcut(keys.or_else(own)).enabled(self.enabled(id)).checked(self.checked(id));
        match id {
            // The window system gives these to what has the keyboard, with the clipboard's content.
            "edit.cut" | "edit.copy" | "edit.paste" => row.as_row(),
            // What these keys do depends on what has the keyboard: a text field, the slides, an object.
            "edit.undo" | "edit.redo" | "edit.selectAll" | "edit.duplicate" => row.as_key(),
            _ => row,
        }
    }

    fn fill(&self, name: &str) -> Vec<Entry> {
        match name {
            "file" => self.file(),
            "slide.new" | "slide.layout" => self.layouts(name),
            "shapes" => SHAPES.iter().map(|(label, id)| self.plain(crate::i18n::tc("shapes", label), format!("tool:{id}"))).collect(),
            "charts" => crate::ribbon::chart_menu_types()
                .into_iter()
                .map(|k| k.map_or(Entry::Line, |k| self.plain(tl!(k.label()), format!(r#"insert.chart {{"type":"{k:?}"}}"#))))
                .collect(),
            "wordArt" => (0..6)
                .map(|i| self.plain(crate::i18n::fmtp(tl!("Decorative Text style {}"), &[&(i + 1)]), format!(r#"insert.wordArt {{"style":{i}}}"#)))
                .collect(),
            "themes" => deckcraft_model::theme::builtin_themes()
                .iter()
                .map(|t| self.plain(crate::i18n::tc("template", &t.name), format!("design.theme {}", serde_json::json!({"name": t.name}))))
                .collect(),
            "documents" => self.documents(),
            _ => Vec::new(),
        }
    }
}

impl Now<'_> {
    /// The open presentations, the one shown ticked.
    fn documents(&self) -> Vec<Entry> {
        let session = &self.app.session;
        let mut out = vec![Entry::Line];
        for (i, d) in session.documents().iter().enumerate() {
            let edited = if d.is_dirty() { format!(" — {}", tl!("Edited")) } else { String::new() };
            let row = Row::new(format!("doc:{}", d.uid), format!("{}{edited}", crate::ribbon::shown_name(d)));
            out.push(row.enabled(!self.busy).checked(Some(session.active_index() == Some(i))).into());
        }
        if out.len() == 1 { Vec::new() } else { out }
    }
}

/// Does what was chosen in the menu bar.
pub fn act(app: &mut SlideApp, ctx: &egui::Context, picked: Picked, keys: &mut mac::Keys) {
    let root = egui::ViewportId::ROOT;
    let id = match picked {
        Picked::Key(key, held) => return keys.press(root, key, held),
        Picked::Row(id) => id,
    };
    if let Some((kind, what)) = id.split_once(':').filter(|(kind, _)| !kind.contains([' ', '.'])) {
        match kind {
            "file" => file::act(app, what),
            "export" if what.is_empty() => file::open_export(app, crate::backstage::ExportTask::Pdf),
            "export" => file::export(app, what),
            "recent" if what.is_empty() => app.open_backstage(crate::backstage::Page::Open),
            "recent" => app.open_path_in_background(what),
            "doc" => {
                if let Some(i) = app.session.documents().iter().position(|d| d.uid.to_string() == what) {
                    app.session.set_active(i);
                }
            }
            "tool" => app.session.set_tool(ToolKind::Shape { preset: what.to_string() }),
            "gallery" => {
                app.ui.tab = "Insert".into();
                app.ui.ribbon_collapsed = false;
                app.open_gallery = Some(what.to_string());
            }
            "url" => app.open_url(what),
            _ => {}
        }
        return;
    }
    match id.as_str() {
        mac::ABOUT => file::act(app, "about"),
        mac::SETTINGS => file::act(app, "settings"),
        mac::UPDATES => file::act(app, "update"),
        // Asks about unsaved changes first, as the window's close button does.
        mac::QUIT => ctx.send_viewport_cmd_to(root, egui::ViewportCommand::Close),
        "edit.cut" => ctx.send_viewport_cmd_to(root, egui::ViewportCommand::RequestCut),
        "edit.copy" => ctx.send_viewport_cmd_to(root, egui::ViewportCommand::RequestCopy),
        "edit.paste" => ctx.send_viewport_cmd_to(root, egui::ViewportCommand::RequestPaste),
        // A second choice of the ticked master view leaves it, as its ribbon button does.
        "view.slideMaster" | "view.handoutMaster" | "view.notesMaster" => {
            let on = Now { app, text: Value::Null, busy: false }.checked(&id) == Some(true);
            let _ = app.run(if on { "view.closeMaster" } else { &id }, serde_json::json!({}));
        }
        "format.painter" if app.session.painter.is_some() => app.session.painter = None,
        _ => {
            let (cmd, params) = command(&id);
            let _ = app.run(cmd, serde_json::from_str(params).unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;
    use deckcraft_engine::Session;
    use serde_json::json;

    fn app() -> SlideApp {
        let mut app = SlideApp::new(Session::with_new(), Services::default());
        app.ui.recent = vec!["/decks/One.pptx".into()];
        app
    }

    fn row(app: &mut SlideApp, id: &str) -> Row {
        bar(app).rows().into_iter().find(|r| r.id == id).cloned().unwrap_or_else(|| panic!("no row {id}"))
    }

    #[test]
    fn every_row_is_a_command_and_has_its_own_id_and_shortcut() {
        let mut app = app();
        let bar = bar(&mut app);
        assert_eq!(bar.problems(), Vec::<String>::new());
        for r in bar.rows() {
            let (cmd, params) = command(&r.id);
            if cmd.contains(':') {
                continue;
            }
            assert!(crate::ribbon::known(cmd), "{}: no such command", r.id);
            assert!(serde_json::from_str::<Value>(params).is_ok(), "{}: parameters", r.id);
        }
        for (_, id) in SHAPES {
            assert!(id == "lineArrow" || deckcraft_geom::preset::info(id).is_some(), "no shape {id}");
        }
    }

    #[test]
    fn every_label_is_in_thai() {
        fn walk(items: &[Item], missing: &mut Vec<&'static str>) {
            let th = crate::i18n::Lang::from_code("th").expect("Thai");
            for i in items {
                let label = match *i {
                    Do(l, _) | Key(l, ..) => l,
                    Sub(l, inner) => {
                        walk(inner, missing);
                        l
                    }
                    Line | Fill(_) => continue,
                };
                if !crate::i18n::has(th, label) {
                    missing.push(label);
                }
            }
        }
        let mut missing = Vec::new();
        for (title, items) in MENUS {
            walk(&[Sub(title, &[])], &mut missing);
            walk(items, &mut missing);
        }
        walk(WINDOW, &mut missing);
        walk(HELP, &mut missing);
        assert_eq!(missing, Vec::<&str>::new(), "add to th.tsv");
    }

    /// Rows follow the app: nothing for the slide without a presentation, only the text rows while
    /// a window has the keyboard, and ticks as things are switched.
    #[test]
    fn rows_are_greyed_and_ticked_as_the_app_is() {
        let mut app = app();
        assert!(row(&mut app, "slide.new").enabled);
        assert!(!row(&mut app, "arrange.group").enabled, "nothing is selected");
        let before = row(&mut app, "view.ruler").checked;
        app.run("view.ruler", json!({})).unwrap();
        assert_ne!(row(&mut app, "view.ruler").checked, before);

        app.run("app.about", json!({})).unwrap();
        assert!(!row(&mut app, "slide.new").enabled);
        assert!(row(&mut app, "edit.copy").enabled, "the window's text can be copied");

        let mut none = SlideApp::new(Session::new(), Services::default());
        assert!(!row(&mut none, "slide.new").enabled && !row(&mut none, "file:save").enabled);
        assert!(row(&mut none, "file:open").enabled);
    }

    #[test]
    fn choosing_a_row_does_it() {
        let (mut app, ctx, mut keys) = (app(), egui::Context::default(), mac::Keys::default());
        let mut pick = |app: &mut SlideApp, id: &str| act(app, &ctx, Picked::Row(id.into()), &mut keys);
        let slides = |app: &SlideApp| app.session.active().map(|d| d.doc.slides.len());
        let before = slides(&app);
        pick(&mut app, "slide.new");
        assert_ne!(slides(&app), before);
        pick(&mut app, "tool:rect");
        assert!(matches!(&app.session.tool.kind, ToolKind::Shape { preset } if preset == "rect"));
        pick(&mut app, "view.slideMaster");
        assert_eq!(row(&mut app, "view.slideMaster").checked, Some(true));
        pick(&mut app, "view.slideMaster");
        assert_eq!(row(&mut app, "view.slideMaster").checked, Some(false));
        pick(&mut app, "file:print");
        assert_eq!(app.backstage.as_ref().map(|b| b.page.id()), Some("print"));
        pick(&mut app, mac::SETTINGS);
        assert_eq!(app.backstage.as_ref().map(|b| b.page.id()), Some("options"));
    }
}
