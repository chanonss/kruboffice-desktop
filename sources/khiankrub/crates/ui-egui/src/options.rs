//! File › Options (#485): a list of panes on the left (General, Display, Proofing, Save,
//! Language, Accessibility, Advanced, Agents), the chosen pane's settings on the right. Only
//! settings WordCraft carries out are shown. Each pane is one function below, so a new setting
//! goes into its pane's function. Settings agents can change too go through `file.options`; the
//! rest live in [`crate::UiState`] (saved in `ui.json`).

use crate::widgets::SteadyUi;
use std::cell::Cell;

use egui::{RichText, Ui, vec2};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use wordcraft_engine::cmd::options::{MAX_WORD_CHARS, PANES};
use wordcraft_geom::Unit;

use crate::WordApp;
use crate::settings_rows as rows;
use crate::theme::{Tokens, semibold};

/// The space inside a text field, as tall as the drop-downs beside it.
pub(crate) const FIELD_MARGIN: egui::Margin = egui::Margin::symmetric(8, 6);

thread_local! {
    // The unit dialogs and the ribbon show lengths in: File › Options › Advanced, copied from the
    // session each frame so dialog code without the app can read it.
    static UNIT: Cell<Unit> = const { Cell::new(Unit::Centimeters) };
    // The region's decimal separator (#838).
    static DECIMAL: Cell<char> = const { Cell::new('.') };
}

/// The unit lengths are shown in (File › Options › Advanced › Measurement units, else
/// centimetres).
pub fn unit() -> Unit {
    UNIT.get()
}

/// The decimal separator lengths are written with (the region's: `,` in Poland).
pub fn decimal() -> char {
    DECIMAL.get()
}

/// `pt` in [`unit`], written the region's way (`2,54 cm`).
pub fn length(pt: f32) -> String {
    unit().format_with(pt, decimal())
}

/// Copy the session's settings the UI reads without the app.
pub(crate) fn sync(app: &WordApp) {
    UNIT.set(app.session.units());
    DECIMAL.set(app.session.region().decimal());
}

/// A length field: the unit's suffix, and numbers written and read with the region's decimal
/// separator (`2,54 cm`). Typing either separator works, and so does another unit (`1 in` in a
/// centimetre field).
pub trait MeasureExt {
    fn measure(self, unit: Unit) -> Self;
    /// The same field showing nothing, not even the unit, until a length is typed in: a value
    /// the selected paragraphs differ in.
    fn measure_blank(self, unit: Unit) -> Self;
}

impl MeasureExt for crate::numfield::NumField<'_> {
    fn measure(self, unit: Unit) -> Self {
        let sep = decimal();
        self.suffix(unit.suffix())
            .custom_formatter(move |n, decimals| {
                let s = egui::emath::format_with_decimals_in_range(n, decimals);
                if sep == '.' { s } else { s.replace('.', &sep.to_string()) }
            })
            .custom_parser(move |text| parse_length(text, unit))
    }
    fn measure_blank(self, unit: Unit) -> Self {
        self.custom_formatter(|_, _| String::new()).custom_parser(move |text| parse_length(text, unit))
    }
}

/// A length typed in a field, in `unit`s.
fn parse_length(text: &str, unit: Unit) -> Option<f64> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    wordcraft_geom::parse_measure(&text, unit).map(|pt| f64::from(pt / unit.pt_per_unit()))
}

/// Regions offered in File › Options › Advanced › Region (any locale tag works through
/// `file.options`): Letter and A4 countries, decimal point and decimal comma.
const REGIONS: [&str; 16] =
    ["en-US", "en-CA", "en-GB", "en-AU", "en-IN", "es-MX", "es-ES", "pt-BR", "fr-FR", "de-DE", "it-IT", "pl-PL", "ru-RU", "ja-JP", "zh-CN", "ko-KR"];

/// The units offered, with their names.
pub const UNITS: [(Unit, &str); 5] = [
    (Unit::Inches, "Inches"),
    (Unit::Centimeters, "Centimeters"),
    (Unit::Millimeters, "Millimeters"),
    (Unit::Points, "Points"),
    (Unit::Picas, "Picas"),
];

/// A category's name in the list. KhianKrub keeps printing with saving and units with the
/// language (OPTS.1), so those two read "Save and Print" and "Language and Region".
pub(crate) fn pane_label(english: &str) -> String {
    match english {
        "Save" => tl!("Save and Print").to_string(),
        "Language" => tl!("Language and Region").to_string(),
        other => tl!(other).to_string(),
    }
}

/// The settings of the category `id`, as rows in cards (OPTS.1, [`crate::settings_rows`]), for the
/// File panel. Agents is reachable by command only (`file.options` with the pane), not from a tile.
pub(crate) fn pane(app: &mut WordApp, ui: &mut Ui, id: &str) {
    match id {
        "agents" => agents(ui),
        "display" => display(app, ui),
        "proofing" => proofing(app, ui),
        "save" => save(app, ui),
        "language" => language(app, ui),
        "accessibility" => accessibility(app, ui),
        "advanced" => advanced(app, ui),
        _ => general(app, ui),
    }
}

/// The settings of every category that match `query`, under "Category › Group" headings. Returns
/// how many there are.
pub(crate) fn search_results(app: &mut WordApp, ui: &mut Ui, query: &str) -> usize {
    rows::reset_search();
    for id in krub_icons::options::CATEGORIES {
        if !PANES.contains(&id) {
            continue;
        }
        rows::set_search(Some((query, &pane_label(krub_icons::options::name(id)))));
        pane(app, ui, id);
    }
    let hits = rows::search_hits();
    rows::reset_search();
    hits
}

/// Change settings through `file.options` (the command agents use).
pub(crate) fn set(app: &mut WordApp, params: Value) {
    if let Err(e) = app.run("file.options", params) {
        app.status(e);
    }
}

/// Run a command for a switch or a list, reporting a failure on the status bar.
fn run(app: &mut WordApp, command: &str, params: Value) {
    if let Err(e) = app.run(command, params) {
        app.status(e);
    }
}

fn general(app: &mut WordApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("User"), None, |r, app| {
        r.row(app, tl!("User name"), tl!("New comments and tracked changes are recorded under this name and these initials."), |ui, app| {
            let mut n = app.session.author.clone();
            if ui.add(egui::TextEdit::singleline(&mut n).margin(FIELD_MARGIN).desired_width(240.0)).changed() {
                app.session.author = n;
            }
        });
        r.row(app, tl!("Initials"), "", |ui, app| {
            let mut i = app.session.initials.clone();
            let hint = app.session.user_initials();
            let edit = egui::TextEdit::singleline(&mut i)
                .margin(FIELD_MARGIN)
                .desired_width(240.0)
                .char_limit(wordcraft_engine::cmd::options::MAX_INITIALS_CHARS)
                .hint_text(hint);
            if ui.add(edit).changed() {
                set(app, json!({"initials": i}));
            }
        });
        r.row(app, tl!("Unit name for stamps"), tl!("Written on the stamps from Insert › Stamp."), |ui, app| stamp_unit_box(app, ui, 240.0, false));
    });
    rows::group(ui, app, tl!("When KhianKrub starts"), None, |r, app| {
        // Only the web has one (owner, 2026-12-24).
        if app.services.browser_recovery.is_some() {
            r.switch(app, tl!("Show the Start screen"), tl!("Opens on the templates and your drafts."), app.ui.start_screen, |app, v| {
                run(app, "ui.startScreen", json!({"value": v}))
            });
        }
        let remember = app.ui.remember_recent;
        let shown = app.ui.recent_shown();
        let desc = if remember {
            crate::i18n::fmt(tl!("Shows {count} documents"), &[("count", &shown.to_string())])
        } else {
            tl!("Off, File › Open Recent lists no documents, and the list is cleared.").to_string()
        };
        let title = tl!("Remember recently opened documents");
        r.expander(
            app,
            "recent",
            title,
            &desc,
            |ui, app| {
                let mut v = remember;
                if rows::switch(ui, &mut v, title).changed() {
                    run(app, "ui.rememberRecent", json!({"value": v}));
                }
            },
            |r, app| {
                r.row(app, tl!("Recent documents to show"), "", |ui, app| {
                    let mut n = app.ui.recent_shown();
                    if ui.add(crate::numfield::NumField::new(&mut n).range(0..=crate::MAX_RECENT).speed(0.2)).changed() {
                        app.ui.recent_count = n;
                    }
                });
            },
        );
        r.row(app, tl!("Panels at start"), tl!("You can still show or hide each panel with the buttons at the top."), |ui, app| {
            startup_panels_combo(app, ui)
        });
        // Only builds that can ask (the desktop app) offer the update check.
        if app.services.latest_release.is_some() {
            r.switch(
                app,
                tl!("Check for updates"),
                tl!("Once a day, KhianKrub asks GitHub whether a newer version has been released, and offers the download. Nothing is sent but the request itself."),
                app.ui.check_updates,
                |app, v| run(app, "ui.checkUpdates", json!({"value": v})),
            );
        }
    });
    rows::group(ui, app, tl!("New documents"), None, |r, app| {
        r.row(
            app,
            tl!("Default font"),
            tl!("Applies to new blank documents. Open documents, files and templates keep their own fonts."),
            |ui, app| new_document_font(app, ui),
        );
        r.row(
            app,
            tl!("Default paper size"),
            tl!("Applies to new blank documents. Open documents, files and templates keep their own paper."),
            |ui, app| new_document_paper(app, ui),
        );
        let m = wordcraft_engine::cmd::options::new_document_margins(&app.session);
        let summary = crate::i18n::fmt(
            tl!("Top {top}, bottom {bottom}, left {left}, right {right}"),
            &[("top", &length(m[0])), ("bottom", &length(m[1])), ("left", &length(m[2])), ("right", &length(m[3]))],
        );
        r.expander(app, "default_margins", tl!("Default margins"), &summary, new_document_margins_reset, |r, app| {
            for (i, side) in ["Top", "Bottom", "Left", "Right"].into_iter().enumerate() {
                r.row(app, tl!(side), "", |ui, app| new_document_margin(app, ui, i));
            }
        });
    });
    if app.services.browser_recovery.is_some() {
        rows::group(ui, app, tl!("Recovery on this device"), None, |r, app| {
            let title = tl!("Keep recovery drafts on this device");
            r.row(
                app,
                title,
                tl!("Drafts stay in this browser. Clearing site data can remove them. On shared devices, discard drafts when finished."),
                |ui, app| {
                    if ui.button(tl!("Manage recovery drafts")).clicked() {
                        run(app, "ui.recoveryDrafts", json!({}));
                    }
                    let mut v = app.ui.local_recovery;
                    if rows::switch(ui, &mut v, title).changed() {
                        run(app, "ui.localRecovery", json!({"value": v}));
                    }
                },
            );
        });
    }
    if app.services.make_default_app.is_some() || cfg!(target_os = "macos") {
        rows::group(ui, app, tl!("Default app"), None, default_app_row);
    }
}

/// The unit name Insert › Stamp writes into its stamps (STAMP.1), e.g. โรงเรียนบ้านลิมุด: saved
/// when the box loses focus; an empty box forgets it. In the side `pane` it is the panes' box.
pub(crate) fn stamp_unit_box(app: &mut WordApp, ui: &mut Ui, width: f32, pane: bool) {
    let saved = app.session.prefs.stamp_unit.clone();
    let id = egui::Id::new("options_stamp_unit");
    let kept = ui.data(|d| d.get_temp::<(Option<String>, String)>(id)).filter(|(was, _)| *was == saved);
    let mut text = kept.map_or_else(|| saved.clone().unwrap_or_default(), |(_, t)| t);
    let (max, hint) = (wordcraft_engine::cmd::stamps::MAX_UNIT_CHARS, wordcraft_engine::cmd::stamps::NO_UNIT);
    let r = if pane {
        let r = krub_icons::kit::text_box(ui, id.with("pane"), tl!("Unit"), hint, &mut text, width);
        crate::stamp_pane::cut_to(&mut text, max);
        r
    } else {
        ui.add(egui::TextEdit::singleline(&mut text).margin(FIELD_MARGIN).desired_width(width).char_limit(max).hint_text(hint))
    };
    if r.lost_focus() && text.trim() != saved.as_deref().unwrap_or("") {
        let v = if text.trim().is_empty() { "auto".to_string() } else { text.trim().to_string() };
        set(app, json!({"stampUnit": v}));
    }
    let now = app.session.prefs.stamp_unit.clone();
    if now != saved {
        text = now.clone().unwrap_or_default();
    }
    ui.data_mut(|d| d.insert_temp(id, (now, text)));
}

/// The sizes the default font size box offers.
const DEFAULT_FONT_SIZES: [f32; 17] = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 15.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];

/// The font and body text size new blank documents start in (`file.options` `defaultFont`,
/// `defaultFontSize`; Design › Set as Default sets them from a document), laid out right to left:
/// the size, the font, and Reset once the user chose one.
fn new_document_font(app: &mut WordApp, ui: &mut Ui) {
    let (font, size) = wordcraft_engine::cmd::options::new_document_font(&app.session);
    let chosen = {
        let (f, z) = app.session.prefs.user_default_font();
        f.is_some() || z.is_some()
    };
    let shown = |v: f32| if v.fract() == 0.0 { format!("{}", v as i32) } else { format!("{v}") };
    egui::ComboBox::from_id_salt("options_default_font_size").selected_text(shown(size)).width(64.0).show_ui(ui, |ui| {
        for v in DEFAULT_FONT_SIZES {
            if ui.selectable_label(v == size, shown(v)).clicked() {
                set(app, json!({"defaultFontSize": v}));
            }
        }
    });
    let families = app.previews.families();
    egui::ComboBox::from_id_salt("options_default_font").selected_text(font.as_str()).width(180.0).height(320.0).show_ui(ui, |ui| {
        for f in &families {
            if ui.selectable_label(f.eq_ignore_ascii_case(&font), f.as_str()).clicked() {
                set(app, json!({"defaultFont": f}));
            }
        }
    });
    if chosen && ui.button(tl!("Reset")).on_hover_text(tl!("Use KhianKrub's default font")).clicked() {
        set(app, json!({"defaultFont": "auto", "defaultFontSize": "auto"}));
    }
}

/// The paper new blank documents start on (`file.options` `defaultPaper`): the Layout › Size
/// papers with their sizes in the measurement unit, and Reset once the user chose one.
fn new_document_paper(app: &mut WordApp, ui: &mut Ui) {
    let (current, _, _) = wordcraft_engine::cmd::options::new_document_paper(&app.session);
    let label = |n: &str, w: f32, h: f32| {
        let name = if n.starts_with("Envelope ") { tl!(n) } else { n };
        format!("{name}   {} × {}", length(w), length(h))
    };
    let shown = wordcraft_geom::PAPER_SIZES.iter().find(|(n, _, _)| *n == current).map_or_else(|| current.to_string(), |(n, w, h)| label(n, *w, *h));
    if app.session.prefs.user_default_paper().is_some()
        && ui.button(tl!("Reset")).on_hover_text(tl!("Use KhianKrub's default paper size (A4)")).clicked()
    {
        set(app, json!({"defaultPaper": "auto"}));
    }
    egui::ComboBox::from_id_salt("options_default_paper").selected_text(shown).width(240.0).height(320.0).show_ui(ui, |ui| {
        for (n, w, h) in wordcraft_geom::PAPER_SIZES {
            if ui.selectable_label(*n == current, label(n, *w, *h)).clicked() {
                set(app, json!({"defaultPaper": n}));
            }
        }
    });
}

/// Reset on the Default margins row, once the user chose margins.
fn new_document_margins_reset(ui: &mut Ui, app: &mut WordApp) {
    if app.session.prefs.user_default_margins().is_some()
        && ui.button(tl!("Reset")).on_hover_text(tl!("Use KhianKrub's default margins (2.54 cm all round)")).clicked()
    {
        set(app, json!({"defaultMargins": "auto"}));
    }
}

/// One side's default margin (`side`: 0 top, 1 bottom, 2 left, 3 right) in the measurement unit.
fn new_document_margin(app: &mut WordApp, ui: &mut Ui, side: usize) {
    const SIDES: [&str; 4] = ["top", "bottom", "left", "right"];
    let unit = unit();
    let ppu = unit.pt_per_unit();
    let m = wordcraft_engine::cmd::options::new_document_margins(&app.session);
    let Some(pt) = m.get(side).copied() else { return };
    let mut v = pt / ppu;
    let range = 0.0..=wordcraft_engine::cmd::options::MAX_DEFAULT_MARGIN / ppu;
    let r = ui.add(crate::numfield::NumField::new(&mut v).speed(3.6 / ppu).range(range).measure(unit).max_decimals(2));
    if r.changed()
        && let Some(key) = SIDES.get(side)
        && ((v * ppu) - pt).abs() >= 0.005
    {
        set(app, json!({"defaultMargins": {*key: v * ppu}}));
    }
}

fn display(app: &mut WordApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("Appearance"), None, |r, app| {
        r.row(app, tl!("Interface theme"), "", |ui, app| theme_combo(app, ui));
        r.row(app, tl!("Top band"), tl!("Its colour and a faint Thai pattern"), |ui, app| band_combos(app, ui));
        r.row(
            app,
            tl!("Interface size"),
            tl!("Makes the ribbon, menus and dialogs larger or smaller. Auto follows your system's display scaling. Document zoom is separate."),
            |ui, app| interface_size_combo(app, ui),
        );
        r.row(
            app,
            tl!("Mouse pointer"),
            tl!("Changes only the arrow. The pointers for typing text, links and resizing stay the system's."),
            |ui, app| pointer_combo(app, ui),
        );
        if app.services.load_system_ui_fonts.is_some() {
            r.row(
                app,
                tl!("Use system interface fonts"),
                tl!("Your browser may ask for access to local fonts. Font files stay on this computer."),
                |ui, app| {
                    if ui.button(tl!("Load fonts")).clicked()
                        && let Some(load) = &app.services.load_system_ui_fonts
                    {
                        load();
                    }
                },
            );
        } else if cfg!(target_arch = "wasm32") {
            r.info(app, tl!("Interface fonts"), tl!("This browser cannot load system interface fonts. Bundled interface fonts are used."));
        }
    });
    rows::group(ui, app, tl!("Ribbon and side panels"), None, |r, app| {
        r.tall_row(app, tl!("Ribbon style"), tl!("Choose how the top ribbon bar is arranged."), |ui, app| {
            ribbon_style_thumbnails(app, ui);
        });
        r.tall_row(
            app,
            tl!("Toolbar and side panel transparency"),
            tl!("How much of the document shows through the ribbon and the side panels."),
            |ui, app| {
                glass_translucency_control(app, ui);
            },
        );
        r.switch(app, tl!("Show numbers on ribbon tabs"), "", app.ui.show_ribbon_tab_numbers, |app, v| app.ui.show_ribbon_tab_numbers = v);
        r.switch(app, tl!("Center the ribbon tabs"), tl!("Off: they start at the left, as in Word."), app.ui.ribbon_tabs_centered, |app, v| {
            app.ui.ribbon_tabs_centered = v
        });
        r.switch(app, tl!("Show the mini toolbar when text is selected"), "", app.ui.mini_toolbar, |app, v| app.ui.mini_toolbar = v);
        r.row(app, tl!("Side panels"), tl!("The side panel shows Text, Page, the selected object and tools such as Comments."), |ui, app| {
            side_panels_combo(app, ui)
        });
        r.row(app, tl!("Ribbon and Quick Access Toolbar"), tl!("Move, hide or add buttons."), |ui, app| {
            if ui.button(tl!("Customize…")).clicked() {
                run(app, "tools.customizeRibbon", json!({}));
            }
        });
    });
    rows::group(ui, app, tl!("Document page"), None, |r, app| {
        // RULER.2: each ruler on its own (as the View tab's Ruler menu); both on shows both.
        let v = &app.session.view;
        let (h, vert) = (v.ruler && v.ruler_horizontal, v.ruler && v.ruler_vertical);
        r.switch(app, tl!("Horizontal Ruler"), "", h, |app, v| run(app, "view.rulerHorizontal", json!({"value": v})));
        r.switch(app, tl!("Vertical Ruler"), "", vert, |app, v| run(app, "view.rulerVertical", json!({"value": v})));
        // The same setting as View › Text Boundaries, kept between runs.
        r.switch(app, tl!("Always show text boundaries"), "", app.session.view.text_boundaries, |app, v| {
            run(app, "view.textBoundaries", json!({"value": v}))
        });
        r.switch(
            app,
            tl!("Dark page (white text on black)"),
            tl!("Show documents with their colours inverted, like View › Switch Modes. Saving, printing and PDFs are unchanged."),
            app.session.view.dark_mode,
            |app, v| run(app, "view.darkMode", json!({"value": v})),
        );
        r.expander(
            app,
            "marks",
            tl!("Formatting marks"),
            tl!("These marks show even when Show/Hide ¶ is off."),
            |_, _| {},
            |r, app| {
                let m = app.session.prefs.marks;
                for (label, key, on) in [
                    ("Tab characters", "tabs", m.tabs),
                    ("Spaces", "spaces", m.spaces),
                    ("Paragraph marks", "paragraphs", m.paragraphs),
                    ("Hidden text", "hidden", m.hidden),
                ] {
                    r.switch(app, tl!(label), "", on, |app, v| set(app, json!({"marks": { key: v }})));
                }
                r.switch(app, tl!("Show all formatting marks"), tl!("The same as Home › Show/Hide ¶."), app.session.view.marks, |app, v| {
                    run(app, "view.marks", json!({"value": v}))
                });
            },
        );
    });
}

fn proofing(app: &mut WordApp, ui: &mut Ui) {
    // #476 (AutoCorrect Options…) goes here, at the top.
    rows::group(ui, app, tl!("As you type"), None, |r, app| {
        let spelling = app.session.view.proofing;
        r.switch(app, tl!("Check spelling as you type"), tl!("Misspelled words get a red wavy line."), spelling, |app, v| {
            set(app, json!({"checkSpelling": v}))
        });
        let grammar = app.session.prefs.mark_grammar;
        r.switch_enabled(app, tl!("Mark grammar errors as you type"), "", grammar, spelling, |app, v| set(app, json!({"markGrammar": v})));
    });
    rows::group(ui, app, tl!("When checking spelling"), None, |r, app| {
        let pr = app.session.prefs.clone();
        for (label, key, on) in [
            ("Ignore words in capitals", "ignoreUppercase", pr.ignore_uppercase),
            ("Ignore words with numbers", "ignoreNumbers", pr.ignore_numbers),
            ("Ignore web and file addresses", "ignoreInternet", pr.ignore_internet),
        ] {
            r.switch(app, tl!(label), "", on, |app, v| set(app, json!({ key: v })));
        }
    });
    rows::group(ui, app, tl!("Custom dictionary"), None, |r, app| {
        let count = wordcraft_engine::proof::user_dictionary().len();
        let desc = if count == 0 {
            tl!("No words yet. Add to Dictionary on a misspelled word puts it here.").to_string()
        } else {
            crate::i18n::fmt(tl!("{count} words"), &[("count", &count.to_string())])
        };
        r.expander(app, "dictionary", tl!("My words"), &desc, |_, _| {}, |r, app| r.block(app, |ui, app| custom_dictionary(app, ui)));
    });
    rows::group(ui, app, tl!("Dictionaries for other languages"), None, |r, app| {
        r.expander(
            app,
            "dictionaries",
            tl!("Dictionaries folder"),
            tl!("Hunspell .aff and .dic files here (pl_PL, pt_BR, it_IT, hr_HR, tr_TR) are used before the system's."),
            |_, _| {},
            |r, app| r.block(app, |ui, app| dictionaries(app, ui)),
        );
    });
}

/// Where the spelling dictionaries come from (#1063): a folder searched before the system's
/// usual places, saved with the settings, and the dictionary each language found. An app started
/// from Finder or the Dock doesn't see `WORDCRAFT_DICTIONARIES`, so this is how it finds a
/// dictionary kept in a folder of the user's own.
fn dictionaries(app: &mut WordApp, ui: &mut Ui) {
    let saved = app.session.prefs.dictionaries_folder.clone().unwrap_or_default();
    let id = egui::Id::new("options_dictionaries_folder");
    let mut folder = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| saved.clone());
    ui.label(tl!("Dictionaries folder:"));
    ui.horizontal(|ui| {
        let r = ui.add(
            egui::TextEdit::singleline(&mut folder).margin(FIELD_MARGIN).desired_width(320.0).hint_text(tl!("Not set: the system's usual places")),
        );
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let changed = folder.trim() != saved;
        if ui.add_enabled(changed, egui::Button::new(tl!("Apply"))).clicked() || (enter && changed) {
            let value = if folder.trim().is_empty() { "auto" } else { folder.trim() };
            match app.run("file.options", json!({"dictionariesFolder": value})) {
                // Shown as saved (`~/` expanded).
                Ok(_) => folder = app.session.prefs.dictionaries_folder.clone().unwrap_or_default(),
                Err(e) => app.status(e),
            }
        }
        if ui.add_enabled(!saved.is_empty(), egui::Button::new(tl!("Clear"))).clicked()
            && app.run("file.options", json!({"dictionariesFolder": "auto"})).is_ok()
        {
            folder.clear();
        }
    });
    ui.data_mut(|d| d.insert_temp(id, folder));
    // The dictionary each language found, looked up again after the folder changes.
    let found_id = egui::Id::new("options_dictionaries_found");
    let generation = wordcraft_engine::proof::dictionary_generation();
    let cached = ui.data(|d| d.get_temp::<(u64, Vec<(String, Option<String>)>)>(found_id)).filter(|(g, _)| *g == generation);
    let found = match cached {
        Some((_, f)) => f,
        None => {
            let f: Vec<(String, Option<String>)> = wordcraft_engine::proof::installed_dictionaries()
                .into_iter()
                .map(|(lang, dic)| (language_name(lang).to_string(), dic.map(|d| d.to_string_lossy().into_owned())))
                .collect();
            ui.data_mut(|d| d.insert_temp(found_id, (generation, f.clone())));
            f
        }
    };
    for (language, file) in found {
        let line = match file {
            Some(f) => crate::i18n::fmt(tl!("{language}: {file}"), &[("language", &language), ("file", &f)]),
            None => crate::i18n::fmt(tl!("{language}: no dictionary found"), &[("language", &language)]),
        };
        ui.add(egui::Label::new(RichText::new(line).small()).truncate());
    }
}

/// The interface name of a language with a Hunspell dictionary.
fn language_name(lang: wordcraft_engine::proof::ProofLang) -> &'static str {
    use wordcraft_engine::proof::ProofLang;
    match lang {
        ProofLang::Pl => tl!("Polish"),
        ProofLang::Pt => tl!("Portuguese (Brazil)"),
        ProofLang::It => tl!("Italian"),
        ProofLang::Hr => tl!("Croatian"),
        ProofLang::Tr => tl!("Turkish"),
        ProofLang::Ru => tl!("Russian"),
        ProofLang::Cs => tl!("Czech"),
        // English uses its bundled word list; Bulgarian has no dictionary yet.
        ProofLang::En | ProofLang::Bg | ProofLang::Other => "",
    }
}

/// The custom dictionary: the words Add to Dictionary kept, each with a Remove button, and a
/// field to add one.
fn custom_dictionary(app: &mut WordApp, ui: &mut Ui) {
    let words = wordcraft_engine::proof::user_dictionary();
    egui::ScrollArea::vertical().id_salt("options_dictionary").max_height(180.0).show(ui, |ui| {
        for w in &words {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(220.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(220.0);
                    ui.add(egui::Label::new(w.as_str()).truncate());
                });
                if ui.small_button(tl!("Remove")).clicked() {
                    set(app, json!({"removeWords": [w]}));
                }
            });
        }
    });
    let id = egui::Id::new("options_dictionary_new");
    let mut word = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        let r = ui.add(
            egui::TextEdit::singleline(&mut word).margin(FIELD_MARGIN).desired_width(220.0).char_limit(MAX_WORD_CHARS).hint_text(tl!("New word")),
        );
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let w = word.trim().to_string();
        let ok = !w.is_empty() && !w.chars().any(char::is_whitespace);
        if (ui.add_enabled(ok, egui::Button::new(tl!("Add"))).clicked() || (enter && ok)) && app.run("file.options", json!({"addWords": [w]})).is_ok()
        {
            word.clear();
        }
    });
    ui.data_mut(|d| d.insert_temp(id, word));
}

fn save(app: &mut WordApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("Saving"), None, |r, app| {
        // The browser can't write to the user's files, so AutoSave can't be turned on there (#176).
        let browser = app.autosave_block() == Some(crate::AutoSaveBlock::Browser);
        let desc = if browser {
            crate::AutoSaveBlock::Browser.reason().to_string()
        } else {
            tl!("AutoSave writes your changes to the file a moment after you stop typing.").to_string()
        };
        r.switch_enabled(app, tl!("AutoSave documents you have saved in KhianKrub"), &desc, app.autosave && !browser, !browser, |app, v| {
            app.autosave = v;
            app.session.autosave = v;
        });
        // The browser saves by downloading: no folders to choose there.
        if !cfg!(target_arch = "wasm32") {
            save_folder(r, app);
        }
    });
    rows::group(ui, app, tl!("Printing"), None, |r, app| {
        r.switch(app, tl!("Print the page color"), "", app.ui.print_backgrounds, |app, v| app.ui.print_backgrounds = v);
        r.switch(
            app,
            tl!("Update fields before printing"),
            tl!("Page numbers, dates and tables of contents are brought up to date first."),
            app.ui.update_fields_before_print,
            |app, v| app.ui.update_fields_before_print = v,
        );
    });
    // The open document's own settings, saved with it: `file.privacyOptions` (#1062) and
    // `file.embedFonts`, honoured when it is saved.
    let name = app.title_stem();
    rows::group(ui, app, tl!("This document"), Some(&name), |r, app| {
        let settings = &app.session.doc.settings;
        let rows_ = [
            (
                "Remove my name when saving",
                "From comments, tracked changes and the file properties. The document you are editing keeps it.",
                "removePersonalInfo",
                settings.remove_personal_info,
            ),
            ("Leave out the date and time of comments and tracked changes when saving", "", "removeDateTime", settings.remove_date_time),
        ];
        for (label, desc, key, value) in rows_ {
            r.switch(app, tl!(label), if desc.is_empty() { "" } else { tl!(desc) }, value, |app, v| {
                run(app, "file.privacyOptions", json!({ key: v }))
            });
        }
        let settings = &app.session.doc.settings;
        let (embed, subset, system) = (settings.embed_fonts, settings.embed_subset, settings.embed_system_fonts);
        let title = tl!("Embed fonts in the file");
        r.expander(
            app,
            "embed",
            title,
            tl!("People who open the document see its text in the fonts you used, even without them installed."),
            |ui, app| {
                let mut v = embed;
                if rows::switch(ui, &mut v, title).changed() {
                    run(app, "file.embedFonts", json!({"embed": v}));
                }
            },
            |r, app| {
                r.switch_enabled(app, tl!("Embed only the characters used in the document"), tl!("Best for reducing file size."), subset, embed, |app, v| {
                    run(app, "file.embedFonts", json!({"subset": v}))
                });
                // Shown the way Word asks it: on leaves the common system fonts out.
                r.switch_enabled(app, tl!("Do not embed common system fonts"), "", !system, embed, |app, v| run(app, "file.embedFonts", json!({"systemFonts": !v})));
                r.info(app, tl!("Fonts that can't be embedded"), tl!("A font whose licence doesn't allow embedding is left out."));
                if cfg!(target_arch = "wasm32") {
                    r.info(
                        app,
                        tl!("In the browser"),
                        tl!("In the browser, the fonts that come with KhianKrub, fonts you add with Add Font… (at the end of the font list) and fonts embedded in documents you opened can be embedded."),
                    );
                }
            },
        );
    });
}

/// Where a new document's save dialog opens (SAVEDIR.2): the folder last used, or one chosen here.
/// A document saved before always opens in its own folder.
fn save_folder(r: &mut rows::Rows, app: &mut WordApp) {
    let saved = app.session.prefs.save_folder.clone();
    let id = egui::Id::new("options_save_folder");
    // Whether "always this folder" is picked though no folder is set yet.
    let picked_always = r.ctx().is_some_and(|c| c.data(|d| d.get_temp::<bool>(id)).unwrap_or(false));
    let always = saved.is_some() || picked_always;
    r.row(
        app,
        tl!("Where to save new files"),
        tl!("A file you have saved before opens the save window in its own folder, with its name."),
        |ui, app| {
            const CHOICES: [(bool, &str); 2] = [(false, "The folder last used"), (true, "Always this folder")];
            egui::ComboBox::from_id_salt("options_save_folder_choice").selected_text(tl!(CHOICES[usize::from(always)].1)).width(200.0).show_ui(
                ui,
                |ui| {
                    for (value, label) in CHOICES {
                        if ui.steady_label(always == value, tl!(label)).clicked() {
                            ui.data_mut(|d| d.insert_temp(id, value));
                            if !value && saved.is_some() {
                                set(app, json!({"saveFolder": "auto"}));
                            }
                        }
                    }
                },
            );
        },
    );
    if always {
        r.indented(|r| {
            let shown = saved.clone().unwrap_or_else(|| tl!("No folder chosen yet").to_string());
            r.row(app, &shown, "", |ui, app| {
                if ui.button(tl!("Choose Folder…")).clicked() {
                    app.pick_save_folder();
                }
            });
        });
    }
}

fn language(app: &mut WordApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("Language"), None, |r, app| {
        r.row(
            app,
            tl!("Interface language"),
            tl!("Automatic follows your system's language. Menus and commands change; your documents don't."),
            |ui, app| language_combo(app, ui),
        );
        // #414 (detect the document's language) goes here.
        r.info(app, tl!("Proofing language"), tl!("Spelling and grammar are checked in English (United States)."));
    });
    rows::group(ui, app, tl!("Region and units"), None, |r, app| {
        r.row(app, tl!("Region"), tl!("New documents' paper size and the decimal separator follow it."), |ui, app| region_combo(app, ui));
        r.row(app, tl!("Measurement units"), tl!("For margins, indents and sizes in dialogs and on the ruler."), |ui, app| units_combo(app, ui));
        r.row(app, tl!("Numerals"), tl!("How digits look on screen. The document doesn't change."), |ui, app| numeral_combo(app, ui));
    });
}

fn accessibility(app: &mut WordApp, ui: &mut Ui) {
    use wordcraft_engine::speech::{MAX_RATE, MIN_RATE};
    rows::group(ui, app, tl!("Motion"), None, |r, app| {
        animations_row(r, app);
        r.switch(
            app,
            tl!("Animate the caret"),
            tl!(
                "On: the caret glides to its new place when you type or use the arrow keys, and its blink fades. Off: it jumps and blinks on and off."
            ),
            app.ui.caret_animation,
            |app, v| run(app, "ui.caretAnimation", json!({"value": v})),
        );
    });
    rows::group(ui, app, tl!("Keyboard"), None, |r, app| {
        r.switch(
            app,
            tl!("Show KeyTips (Alt or F10)"),
            tl!("Letters on the ribbon to reach every button from the keyboard."),
            app.ui.keytips_enabled,
            |app, v| run(app, "ui.keytips", json!({"value": v})),
        );
        r.row(app, tl!("Keyboard shortcuts"), tl!("Change the keys for any command."), |ui, app| {
            if ui.button(tl!("Customize…")).clicked() {
                run(app, "tools.customizeKeyboard", json!({}));
            }
        });
    });
    rows::group(ui, app, tl!("Read Aloud"), None, |r, app| {
        r.row(app, tl!("Speed"), "", |ui, app| {
            let mut rate = app.session.read_aloud.rate();
            let s = ui.add(egui::Slider::new(&mut rate, MIN_RATE..=MAX_RATE).step_by(0.05).custom_formatter(|v, _| format!("{v:.2}×")));
            if s.changed() {
                run(app, "readAloud.speed", json!({"value": rate}));
            }
        });
        r.switch(app, tl!("Skip citations & bibliography"), "", app.session.read_aloud.skip_citations, |app, v| {
            run(app, "readAloud.skipCitations", json!({"value": v}))
        });
    });
}

fn advanced(app: &mut WordApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("Editing"), None, |r, app| {
        let pr = app.session.prefs.clone();
        r.switch(app, tl!("Typing replaces selected text"), "", pr.typing_replaces_selection, |app, v| {
            set(app, json!({"typingReplacesSelection": v}))
        });
        r.switch(app, tl!("Use the Insert key to switch overtype on and off"), "", pr.insert_key_overtype, |app, v| {
            set(app, json!({"insertKeyOvertype": v}))
        });
        r.switch(app, tl!("Overtype"), tl!("Typing replaces the characters after the caret."), pr.overtype, |app, v| {
            set(app, json!({"overtype": v}))
        });
        r.switch(
            app,
            tl!("Show alignment guides when moving pictures and shapes"),
            tl!("Moved objects snap to the page's edges and centre, the margins and other objects. Hold Alt to move freely."),
            app.ui.alignment_guides,
            |app, v| run(app, "ui.alignmentGuides", json!({"value": v})),
        );
    });
    rows::group(ui, app, tl!("Fonts"), None, |r, app| {
        r.switch(app, tl!("Tell me where to get a document's missing fonts"), "", app.ui.font_download_notice, |app, v| {
            app.ui.font_download_notice = v
        });
    });
}

fn agents(ui: &mut Ui) {
    ui.label(RichText::new(tl!("Agents")).font(semibold(15.0)));
    ui.label(tl!("Every command is available to scripts and AI agents: run `wordcraft-cli mcp` for an MCP server, or start the app with `--control <port>` for the JSON control channel."));
}

fn theme_combo(app: &mut WordApp, ui: &mut Ui) {
    use crate::theme::Appearance;
    egui::ComboBox::from_id_salt("interface_theme").selected_text(tl!(app.ui.theme.label())).width(220.0).show_ui(ui, |ui| {
        for a in Appearance::ALL {
            if ui.steady_label(app.ui.theme == a, tl!(a.label())).clicked() {
                run(app, "ui.theme", json!({"value": a.code()}));
            }
        }
    });
}

/// The band at the top: its colour and a faint Thai motif, each item shown with a sample. Right
/// to left: the motif, then the colour.
fn band_combos(app: &mut WordApp, ui: &mut Ui) {
    use crate::theme::{BandColor, BandMotif};
    let dark = Tokens::get(ui.ctx()).dark;
    let color = app.ui.band_color;
    let shade = |c: BandColor| if dark { c.dark() } else { c.light() };
    // A small band-coloured tile before a picker item's name, with the motif on it.
    let sample = |ui: &mut Ui, c: BandColor, m: BandMotif| {
        let (r, _) = ui.allocate_exact_size(vec2(44.0, 18.0), egui::Sense::hover());
        ui.painter().rect_filled(r, 3.0, shade(c));
        crate::band_motifs::paint_sample(&ui.painter().with_clip_rect(r), r, m);
    };
    let motif = app.ui.band_motif;
    // Side by side in a narrow window's card too.
    let (motif_w, color_w) = if ui.ctx().content_rect().width() < 900.0 { (98.0, 88.0) } else { (150.0, 130.0) };
    egui::ComboBox::from_id_salt("band_motif").selected_text(tl!(motif.label())).width(motif_w).show_ui(ui, |ui| {
        for m in BandMotif::ALL {
            let resp = ui
                .horizontal(|ui| {
                    sample(ui, color, m);
                    ui.steady_label(motif == m, tl!(m.label()))
                })
                .inner;
            if resp.clicked() {
                run(app, "ui.bandMotif", json!({"value": m.code()}));
            }
        }
    });
    egui::ComboBox::from_id_salt("band_color").selected_text(tl!(color.label())).width(color_w).show_ui(ui, |ui| {
        for c in BandColor::ALL {
            let resp = ui
                .horizontal(|ui| {
                    sample(ui, c, BandMotif::None);
                    ui.steady_label(color == c, tl!(c.label()))
                })
                .inner;
            if resp.clicked() {
                run(app, "ui.bandColor", json!({"value": c.code()}));
            }
        }
    });
    sample(ui, color, motif);
}

/// Ribbon bar style picker (File › Options › General › Ribbon style): 3 visual UI thumbnails.
fn glass_translucency_control(app: &mut WordApp, ui: &mut Ui) {
    use egui::{Color32, CornerRadius, Rect, Sense, Stroke, pos2};
    let t = Tokens::get(ui.ctx());
    let opacity = app.ui.glass_opacity.clamp(0.0, 1.0);

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;

        // 1. Live miniature document + translucent ribbon preview card.
        let card_size = egui::vec2(260.0, 96.0);
        let (card_rect, _) = ui.allocate_exact_size(card_size, Sense::hover());
        let p = ui.painter_at(card_rect);
        let radius = CornerRadius::same(10);

        // Canvas background + white miniature page.
        p.rect_filled(card_rect, radius, if t.dark { Color32::from_rgb(36, 40, 50) } else { Color32::from_rgb(232, 236, 241) });
        let page = Rect::from_min_max(pos2(card_rect.min.x + 14.0, card_rect.min.y + 8.0), pos2(card_rect.max.x - 14.0, card_rect.max.y));
        p.rect_filled(page, CornerRadius::same(3), Color32::WHITE);

        // Mini document content (heading + text lines + blue table header).
        let text_x = page.min.x + 12.0;
        let text_w = (page.width() - 24.0).max(20.0);
        p.rect_filled(
            Rect::from_min_size(pos2(text_x, page.min.y + 10.0), egui::vec2(text_w * 0.65, 5.0)),
            CornerRadius::same(2),
            Color32::from_rgb(30, 58, 138),
        );
        for row in 0..3 {
            let y = page.min.y + 21.0 + row as f32 * 8.0;
            let w = if row == 2 { text_w * 0.72 } else { text_w };
            p.rect_filled(Rect::from_min_size(pos2(text_x, y), egui::vec2(w, 3.5)), CornerRadius::same(2), Color32::from_rgb(100, 116, 139));
        }
        // Mini table
        let tbl_top = page.min.y + 48.0;
        p.rect_filled(Rect::from_min_size(pos2(text_x, tbl_top), egui::vec2(text_w, 10.0)), CornerRadius::same(2), Color32::from_rgb(29, 78, 216));
        p.rect_filled(
            Rect::from_min_size(pos2(text_x, tbl_top + 12.0), egui::vec2(text_w, 9.0)),
            CornerRadius::same(2),
            Color32::from_rgb(219, 234, 254),
        );
        p.rect_filled(
            Rect::from_min_size(pos2(text_x, tbl_top + 23.0), egui::vec2(text_w, 9.0)),
            CornerRadius::same(2),
            Color32::from_rgb(241, 245, 249),
        );

        // Translucent ribbon overlay responding live to `opacity`.
        let bar_rect = Rect::from_min_max(card_rect.min, pos2(card_rect.max.x, card_rect.min.y + 46.0));
        let bar_alpha = ((0.58 + opacity * 0.40) * 255.0).round().clamp(0.0, 255.0) as u8;
        let bar_fill =
            if t.dark { Color32::from_rgba_unmultiplied(34, 38, 48, bar_alpha) } else { Color32::from_rgba_unmultiplied(255, 255, 255, bar_alpha) };
        p.rect_filled(bar_rect, CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }, bar_fill);
        p.line_segment([bar_rect.left_bottom(), bar_rect.right_bottom()], Stroke::new(1.0, Color32::from_rgba_unmultiplied(15, 23, 42, 24)));

        // Row 1: active app-colored tab pill + inactive tab indicators.
        let tab_y = bar_rect.min.y + 7.0;
        p.rect_filled(Rect::from_min_size(pos2(bar_rect.min.x + 12.0, tab_y), egui::vec2(38.0, 11.0)), CornerRadius::same(6), t.accent);
        for i in 0..3 {
            p.rect_filled(
                Rect::from_min_size(pos2(bar_rect.min.x + 56.0 + i as f32 * 30.0, tab_y + 3.0), egui::vec2(22.0, 5.0)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(100, 116, 139, 140),
            );
        }

        // Row 2: 3 translucent grouped capsules.
        let cap_y = bar_rect.min.y + 23.0;
        let cap_alpha = ((0.72 + opacity * 0.28) * 255.0).round().clamp(0.0, 255.0) as u8;
        let cap_fill =
            if t.dark { Color32::from_rgba_unmultiplied(48, 54, 68, cap_alpha) } else { Color32::from_rgba_unmultiplied(255, 255, 255, cap_alpha) };
        let cap_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(148, 163, 184, 90));
        for &(cx, cw) in &[(12.0, 74.0), (92.0, 62.0), (160.0, 86.0)] {
            let cr = Rect::from_min_size(pos2(bar_rect.min.x + cx, cap_y), egui::vec2(cw, 16.0));
            p.rect_filled(cr, CornerRadius::same(8), cap_fill);
            p.rect_stroke(cr, CornerRadius::same(8), cap_stroke, egui::StrokeKind::Inside);
        }

        // Card border.
        p.rect_stroke(card_rect, radius, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);

        // 2. The slider.
        let setting = krub_glass::Setting {
            name: tl!("Toolbar and side panel transparency"),
            clear: tl!("Clear (see-through)"),
            solid: tl!("Solid (not see-through)"),
            dim: t.text_dim,
            accent: t.accent,
        };
        setting.show(ui, &mut app.ui.glass_opacity);
    });
}

fn ribbon_style_thumbnails(app: &mut WordApp, ui: &mut Ui) {
    use crate::theme::RibbonStyle;
    use egui::{Color32, Rect, Stroke, pos2};
    let t = Tokens::get(ui.ctx());
    let current = app.ui.ribbon_style;
    let card_w = 112.0;
    let card_h = 74.0;
    let thumb_h = 48.0;

    // On to a second line in a narrow window: a wider row would push the rows below past the edge.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        for style in RibbonStyle::ALL {
            let selected = current == style;
            let (card, resp) = ui.allocate_exact_size(vec2(card_w, card_h), egui::Sense::click());
            let label = tl!(style.label());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, label));

            let p = ui.painter();
            let card_bg = if selected {
                t.checked.gamma_multiply(0.55)
            } else if resp.hovered() {
                t.checked.gamma_multiply(0.35)
            } else {
                t.panel
            };
            let card_stroke = if selected {
                Stroke::new(1.5, t.checked_border)
            } else if resp.hovered() {
                Stroke::new(1.0, t.checked_border)
            } else {
                Stroke::new(1.0, t.border)
            };
            p.rect(card, egui::CornerRadius::same(8), card_bg, card_stroke, egui::StrokeKind::Inside);

            // Mini UI preview area inside the card.
            let preview = Rect::from_min_size(pos2(card.min.x + 5.0, card.min.y + 5.0), vec2(card_w - 10.0, thumb_h));
            let canvas_bg = if t.dark { Color32::from_rgb(0x18, 0x1C, 0x26) } else { Color32::from_rgb(0xE5, 0xEA, 0xF2) };
            let page_bg = if t.dark { Color32::from_rgb(0x23, 0x28, 0x36) } else { Color32::WHITE };
            let page_line = if t.dark { Color32::from_rgb(0x3B, 0x42, 0x56) } else { Color32::from_rgb(0xCB, 0xD5, 0xE1) };
            p.rect(preview, egui::CornerRadius::same(5), canvas_bg, Stroke::new(0.75, t.border), egui::StrokeKind::Inside);

            // Mini document page peeking under the bar.
            let page = Rect::from_min_max(pos2(preview.min.x + 12.0, preview.min.y + 20.0), pos2(preview.max.x - 12.0, preview.max.y - 1.0));
            p.rect_filled(page, egui::CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, page_bg);
            p.rect_filled(
                Rect::from_min_size(pos2(page.min.x + 5.0, page.min.y + 10.0), vec2(page.width() * 0.55, 3.0)),
                1.5,
                Color32::from_rgba_unmultiplied(59, 130, 246, 120),
            );
            p.rect_filled(Rect::from_min_size(pos2(page.min.x + 5.0, page.min.y + 16.0), vec2(page.width() - 10.0, 2.0)), 1.0, page_line);
            p.rect_filled(Rect::from_min_size(pos2(page.min.x + 5.0, page.min.y + 21.0), vec2(page.width() * 0.75, 2.0)), 1.0, page_line);

            // Mini Row 1: Top bar (coloured band vs translucent).
            let top_bar = Rect::from_min_size(preview.min, vec2(preview.width(), 11.0));
            let top_bg = if style.full_glass() {
                if t.dark { Color32::from_rgba_unmultiplied(38, 44, 60, 230) } else { Color32::from_rgba_unmultiplied(248, 250, 254, 238) }
            } else {
                t.tab_strip
            };
            p.rect_filled(top_bar, egui::CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, top_bg);
            // Mini traffic lights + active/idle tab pills.
            for (idx, c) in [Color32::from_rgb(255, 95, 87), Color32::from_rgb(254, 188, 46), Color32::from_rgb(40, 200, 64)].into_iter().enumerate()
            {
                p.circle_filled(pos2(top_bar.min.x + 5.0 + idx as f32 * 4.2, top_bar.center().y), 1.4, c);
            }
            let active_tab =
                if style.full_glass() { if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 64) } else { Color32::WHITE } } else { t.ribbon };
            let idle_tab = if style.full_glass() {
                if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 80) } else { Color32::from_rgba_unmultiplied(30, 41, 59, 80) }
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 115)
            };
            p.rect_filled(Rect::from_min_size(pos2(top_bar.min.x + 21.0, top_bar.min.y + 3.0), vec2(15.0, 5.0)), 2.5, active_tab);
            p.rect_filled(Rect::from_min_size(pos2(top_bar.min.x + 39.0, top_bar.min.y + 3.5), vec2(12.0, 4.0)), 2.0, idle_tab);
            p.rect_filled(Rect::from_min_size(pos2(top_bar.min.x + 54.0, top_bar.min.y + 3.5), vec2(12.0, 4.0)), 2.0, idle_tab);

            // Mini Row 2: Grouped capsules vs single translucent bar.
            let pill_bg = if t.dark { Color32::from_rgba_unmultiplied(44, 52, 70, 236) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 236) };
            let pill_rim = if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 42) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 26) };
            let dot = if t.dark { Color32::from_rgb(203, 213, 225) } else { Color32::from_rgb(71, 85, 105) };
            if style.has_bubbles() {
                let y = top_bar.max.y + 3.5;
                let specs = [(6.0, 18.0), (27.0, 38.0), (68.0, 26.0)];
                for (dx, w) in specs {
                    let pill = Rect::from_min_size(pos2(preview.min.x + dx, y), vec2(w, 10.0));
                    p.rect(pill, egui::CornerRadius::same(5), pill_bg, Stroke::new(0.6, pill_rim), egui::StrokeKind::Inside);
                    p.circle_filled(pos2(pill.min.x + 5.0, pill.center().y), 1.6, Color32::from_rgb(59, 130, 246));
                    if w > 22.0 {
                        p.rect_filled(
                            Rect::from_min_size(pos2(pill.min.x + 10.0, pill.center().y - 1.5), vec2(w - 18.0, 3.0)),
                            1.5,
                            dot.gamma_multiply(0.55),
                        );
                        p.circle_filled(pos2(pill.max.x - 4.5, pill.center().y), 1.6, Color32::from_rgb(245, 158, 11));
                    } else {
                        p.circle_filled(pos2(pill.max.x - 4.5, pill.center().y), 1.6, dot);
                    }
                }
            } else {
                let strip = Rect::from_min_size(pos2(preview.min.x + 1.0, top_bar.max.y), vec2(preview.width() - 2.0, 12.0));
                p.rect_filled(strip, 0.0, pill_bg);
                p.line_segment([strip.left_bottom(), strip.right_bottom()], Stroke::new(0.6, pill_rim));
                let cy = strip.center().y;
                p.circle_filled(pos2(strip.min.x + 10.0, cy), 1.6, Color32::from_rgb(59, 130, 246));
                p.circle_filled(pos2(strip.min.x + 17.0, cy), 1.6, dot);
                p.line_segment(
                    [pos2(strip.min.x + 23.0, strip.min.y + 2.5), pos2(strip.min.x + 23.0, strip.max.y - 2.5)],
                    Stroke::new(0.6, pill_rim),
                );
                p.rect_filled(Rect::from_min_size(pos2(strip.min.x + 28.0, cy - 1.5), vec2(22.0, 3.0)), 1.5, dot.gamma_multiply(0.55));
                p.circle_filled(pos2(strip.min.x + 56.0, cy), 1.6, Color32::from_rgb(245, 158, 11));
                p.line_segment(
                    [pos2(strip.min.x + 63.0, strip.min.y + 2.5), pos2(strip.min.x + 63.0, strip.max.y - 2.5)],
                    Stroke::new(0.6, pill_rim),
                );
                p.circle_filled(pos2(strip.min.x + 70.0, cy), 1.6, dot);
                p.circle_filled(pos2(strip.min.x + 77.0, cy), 1.6, dot);
            }

            // Label underneath the thumbnail.
            let text_y = preview.max.y + (card.max.y - preview.max.y) * 0.5;
            p.text(
                pos2(card.center().x, text_y),
                egui::Align2::CENTER_CENTER,
                label,
                if selected { crate::theme::semibold(11.0) } else { crate::theme::medium(11.0) },
                if selected { t.text } else { t.text_dim },
            );

            if resp.clicked() {
                run(app, "ui.ribbonStyle", json!({"value": style.code()}));
            }
        }
    });
}

/// Interface size (#475, #822): Auto, which keeps the system's display scale and shows the size it
/// draws at, or an absolute size, so "100%" means one screen pixel per point.
fn interface_size_combo(app: &mut WordApp, ui: &mut Ui) {
    use crate::theme::InterfaceSize;
    let size = app.ui.interface_size;
    let native = ui.ctx().native_pixels_per_point().unwrap_or(1.0);
    let auto = crate::i18n::fmt(tl!("Auto ({percent}%)"), &[("percent", &InterfaceSize::AUTO.drawn_percent(native).to_string())]);
    let selected = size.percent().map_or_else(|| auto.clone(), |pct| format!("{pct}%"));
    // SIZEGUARD.1: a size too large for this screen is greyed out, and a new size is on trial
    // until the user keeps it (`WordApp::size_trial_box`).
    let native = crate::theme::usable_scale(native);
    let monitor = app.screen.pixels();
    egui::ComboBox::from_id_salt("interface_size").selected_text(selected).width(220.0).show_ui(ui, |ui| {
        if ui.steady_label(size.is_auto(), auto).clicked() {
            run(app, "ui.interfaceSize", json!({"value": "auto", "confirm": true}));
        }
        for pct in InterfaceSize::PRESETS {
            let fits = InterfaceSize::from_percent(f64::from(pct)).is_some_and(|s| krub_icons::ui_size::fits(s.zoom_factor(native), native, monitor));
            let item = ui.add_enabled_ui(fits, |ui| ui.steady_label(size.percent() == Some(pct), format!("{pct}%"))).inner;
            let item = item.on_disabled_hover_text(tl!("Too large for this screen"));
            if item.clicked() {
                run(app, "ui.interfaceSize", json!({"percent": pct, "confirm": true}));
            }
        }
    });
}

/// Which side Navigation and the side panel sit on (owner, 2026-11-30: SIDE.1).
fn side_panels_combo(app: &mut WordApp, ui: &mut Ui) {
    const CHOICES: [(bool, &str); 2] = [(false, "Navigation left, side panel right"), (true, "Side panel left, Navigation right")];
    let swapped = app.ui.panels_swapped;
    egui::ComboBox::from_id_salt("side_panels").selected_text(tl!(CHOICES[usize::from(swapped)].1)).width(260.0).show_ui(ui, |ui| {
        for (value, label) in CHOICES {
            if ui.steady_label(swapped == value, tl!(label)).clicked() {
                app.ui.panels_swapped = value;
            }
        }
    });
}

/// Which side panels show when the app starts (owner, 2026-11-30: SIDE.2). A change shows its
/// effect at once.
fn startup_panels_combo(app: &mut WordApp, ui: &mut Ui) {
    use crate::StartupPanels;
    let current = app.ui.startup_panels;
    egui::ComboBox::from_id_salt("startup_panels").selected_text(tl!(current.label())).width(260.0).show_ui(ui, |ui| {
        for value in StartupPanels::ALL {
            if ui.steady_label(current == value, tl!(value.label())).clicked() && value != current {
                app.ui.startup_panels = value;
                crate::panes::show_panels(app, ui.ctx(), value, false);
            }
        }
    });
}

/// The mouse pointer's arrow: the system's or one of KrubOffice's eight pictures, each shown
/// beside its name. Right to left: the list, then the chosen arrow.
fn pointer_combo(app: &mut WordApp, ui: &mut Ui) {
    use crate::pointer::Pointer;
    let current = app.ui.pointer;
    let width = crate::pointer::picker_width(ui, 20.0, Pointer::ALL.map(|p| tl!(p.label())));
    egui::ComboBox::from_id_salt("mouse_pointer").selected_text(tl!(current.label())).width(width).show_ui(ui, |ui| {
        ui.set_min_width(ui.available_width());
        for p in Pointer::ALL {
            let row = ui.horizontal(|ui| {
                p.preview(ui, 20.0);
                ui.steady_label(current == p, tl!(p.label()))
            });
            if row.inner.clicked() {
                run(app, "ui.pointer", json!({"value": p.code()}));
            }
        }
    });
    current.preview(ui, 20.0);
}

/// Animation effects: on, off, or follow the system's setting (the default). Under "Use system
/// setting" the row says what the system reports, so it is plain what the choice comes to here.
fn animations_row(r: &mut rows::Rows, app: &mut WordApp) {
    use crate::theme::Animations;
    let mut desc = tl!("Smooth scrolling and zooming, and menus and buttons that fade in. Off shows every change at once.").to_string();
    if app.ui.animations == Animations::System {
        let reported = match app.system_animations() {
            Some(true) => tl!("Your system has animation effects turned on."),
            Some(false) => tl!("Your system has animation effects turned off."),
            None => tl!("Your system doesn't report an animation setting, so animation effects stay on."),
        };
        desc = format!("{desc} {reported}");
    }
    r.row(app, tl!("Animation effects"), &desc, |ui, app| {
        egui::ComboBox::from_id_salt("animation_effects").selected_text(tl!(app.ui.animations.label())).width(220.0).show_ui(ui, |ui| {
            for a in Animations::ALL {
                if ui.steady_label(app.ui.animations == a, tl!(a.label())).clicked() {
                    run(app, "ui.animations", json!({"value": a.code()}));
                }
            }
        });
    });
}

/// Interface language: follow the system (the default) or pick one (#8).
fn language_combo(app: &mut WordApp, ui: &mut Ui) {
    use crate::i18n::{AUTO, Lang};
    let system = crate::i18n::system_lang();
    let auto_label = crate::i18n::fmt(tl!("Automatic ({language})"), &[("language", system.name())]);
    let current = if app.ui.language == AUTO { auto_label.clone() } else { Lang::from_pref(&app.ui.language).name().to_string() };
    egui::ComboBox::from_id_salt("interface_language").selected_text(current).width(220.0).show_ui(ui, |ui| {
        if ui.selectable_label(app.ui.language == AUTO, auto_label.as_str()).clicked() {
            run(app, "ui.language", json!({"value": AUTO}));
        }
        for lang in Lang::all() {
            if ui.selectable_label(app.ui.language == lang.code(), lang.name()).clicked() {
                run(app, "ui.language", json!({"value": lang.code()}));
            }
        }
    });
}

/// The unit lengths are shown in: the user's choice, else centimetres (UNITS.1); Automatic shows
/// "Automatic (Centimeters)".
fn units_combo(app: &mut WordApp, ui: &mut Ui) {
    let units = app.session.units();
    let auto = app.session.prefs.units.is_none();
    let name = UNITS.iter().find(|(u, _)| *u == units).map_or("Inches", |(_, n)| n);
    let shown = if auto { format!("{} ({})", tl!("Automatic"), tl!(name)) } else { tl!(name).to_string() };
    egui::ComboBox::from_id_salt("options_units").selected_text(shown).width(220.0).show_ui(ui, |ui| {
        if ui.steady_label(auto, tl!("Automatic")).clicked() {
            set(app, json!({"units": "auto"}));
        }
        for (u, label) in UNITS {
            if ui.steady_label(!auto && units == u, tl!(label)).clicked() {
                set(app, json!({"units": u}));
            }
        }
    });
}

/// The region new documents' paper and the decimal separator follow; Automatic is the system's
/// (#838). Units no longer follow it (UNITS.1).
fn region_combo(app: &mut WordApp, ui: &mut Ui) {
    let chosen = app.session.prefs.region.clone();
    let system = &app.session.system_region;
    let system_tag = if system.territory.is_empty() { system.language.clone() } else { format!("{}-{}", system.language, system.territory) };
    let automatic = crate::i18n::fmt(tl!("Automatic ({region})"), &[("region", system_tag.as_str())]);
    let shown = chosen.clone().unwrap_or_else(|| automatic.clone());
    egui::ComboBox::from_id_salt("options_region").selected_text(shown).width(220.0).show_ui(ui, |ui| {
        if ui.steady_label(chosen.is_none(), automatic.as_str()).clicked() {
            set(app, json!({"region": "auto"}));
        }
        for tag in REGIONS {
            if ui.steady_label(chosen.as_deref() == Some(tag), tag).clicked() {
                set(app, json!({"region": tag}));
            }
        }
    });
}

/// Deserialize `input` over `T`'s defaults one setting at a time: a value of the wrong type is
/// dropped (its default stays) instead of failing the whole read. Objects nest (`editing`).
pub fn lenient<T: Serialize + DeserializeOwned + Default>(input: &Value) -> T {
    let mut base = serde_json::to_value(T::default()).unwrap_or(Value::Null);
    if base.is_object() {
        overlay::<T>(&mut base, &mut Vec::new(), input, 0);
    }
    serde_json::from_value(base).unwrap_or_default()
}

/// The object at `path` inside `root`.
fn object_at<'a>(root: &'a mut Value, path: &[String]) -> Option<&'a mut Map<String, Value>> {
    let mut v = root;
    for k in path {
        v = v.as_object_mut()?.get_mut(k)?;
    }
    v.as_object_mut()
}

fn overlay<T: DeserializeOwned>(root: &mut Value, path: &mut Vec<String>, input: &Value, depth: usize) {
    let Some(map) = input.as_object() else { return };
    for (k, v) in map {
        let Some(parent) = object_at(root, path) else { return };
        let old = parent.get(k).cloned();
        if depth < 4 && v.is_object() && old.as_ref().is_some_and(Value::is_object) {
            path.push(k.clone());
            overlay::<T>(root, path, v, depth + 1);
            path.pop();
            continue;
        }
        parent.insert(k.clone(), v.clone());
        if serde_json::from_value::<T>(root.clone()).is_err()
            && let Some(parent) = object_at(root, path)
        {
            match old {
                Some(o) => parent.insert(k.clone(), o),
                None => parent.remove(k),
            };
        }
    }
}

/// File ▸ Options ▸ General: make KhianKrub the default app for Word documents (#295). Only where
/// the host can (`Services::make_default_app`: Windows opens Default apps, Linux and BSD use
/// `xdg-mime`); macOS says how to do it in Finder, the web shows nothing.
fn default_app_row(r: &mut rows::Rows, app: &mut WordApp) {
    if app.services.make_default_app.is_some() {
        let hint = if cfg!(target_os = "windows") {
            tl!("Opens Settings › Default apps, where you choose KhianKrub for .docx and the other document types.")
        } else {
            tl!("Opens .docx, .doc, .rtf and .odt files and Word templates with KhianKrub from now on.")
        };
        r.row(app, tl!("Open Word documents with KhianKrub"), hint, |ui, app| {
            if ui.button(tl!("Make Default…")).clicked() {
                // Straight to the hook, not through `run`: only a click may change system defaults.
                let _ = app.make_default_app();
            }
        });
    } else {
        r.info(
            app,
            tl!("Open Word documents with KhianKrub"),
            tl!("To open Word documents with KhianKrub by default: select one in Finder, choose File › Get Info, pick KhianKrub under Open with, then click Change All."),
        );
    }
}

/// File ▸ Options ▸ Numerals: how digits look on screen (display only, like Word's
/// File › Options › Advanced › Numeral).
fn numeral_combo(app: &mut WordApp, ui: &mut Ui) {
    use wordcraft_layout::NumeralMode;
    let mut sel = app.session.view.numeral;
    egui::ComboBox::from_id_salt("numerals").selected_text(tl!(sel.label())).width(220.0).show_ui(ui, |ui| {
        for m in [NumeralMode::Arabic, NumeralMode::Hindi, NumeralMode::Context, NumeralMode::System] {
            ui.steady_value(&mut sel, m, tl!(m.label()));
        }
    });
    if sel != app.session.view.numeral {
        run(app, "view.numeral", json!({ "value": sel }));
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;
    use serde_json::json;
    use wordcraft_geom::Unit;

    use super::{decimal, length, unit};

    use crate::theme::Appearance;
    use crate::{Services, UiState, WordApp};

    /// Scrolls the File panel to the control `label` and clicks it.
    fn press(h: &mut egui_kittest::Harness<'_, WordApp>, label: &str) {
        h.get_by_label(label).scroll_to_me();
        h.run_steps(3);
        h.get_by_label(label).click();
    }

    fn app() -> WordApp {
        WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Services::default())
    }

    /// The Language page offers the interface language (English or Thai) above the proofing language.
    #[test]
    fn language_page_offers_the_interface_language() {
        let mut a = app();
        a.run("ui.backstage", json!({"value": true, "page": "options"})).unwrap();
        a.ui.options_pane = "language".into();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert!(h.query_by_label("Proofing language").is_some(), "the Language page is showing");
        assert!(h.query_by_label("Interface language").is_some());
    }

    /// File › Options settings come back after a restart, and a `ui.json` with a wrong value in
    /// one setting keeps every other setting (#485).
    #[test]
    fn options_survive_a_restart_and_junk_in_ui_json() {
        let mut a = app();
        a.run(
            "file.options",
            json!({"initials": "VK", "units": "centimeters", "typingReplacesSelection": false, "marks": {"tabs": true}, "ignoreNumbers": false, "addWords": ["zqxoptionsword"]}),
        )
        .unwrap();
        a.ui.recent_count = 30;
        a.ui.print_backgrounds = true;
        assert!(a.ui.show_ribbon_tab_numbers);
        a.ui.show_ribbon_tab_numbers = false;
        assert!(!a.ui.ribbon_tabs_centered, "at the left by default (RIBBON.2)");
        a.ui.ribbon_tabs_centered = true;
        assert!(!a.ui.panels_swapped, "Navigation on the left by default");
        a.ui.panels_swapped = true;
        assert_eq!(a.ui.startup_panels, crate::StartupPanels::SidePanelOnly, "side panel only by default");
        a.ui.startup_panels = crate::StartupPanels::NavigationOnly;
        let saved = serde_json::to_vec(&a.prefs()).unwrap();
        assert!(String::from_utf8_lossy(&saved).contains(r#""startupPanels":"navigationOnly""#));
        let mut b = app();
        b.apply_prefs(UiState::from_json(&saved).unwrap());
        assert_eq!(b.session.prefs, a.session.prefs);
        assert_eq!(b.session.prefs.units, Some(Unit::Centimeters));
        assert_eq!(b.session.initials, "VK");
        assert_eq!((b.ui.recent_count, b.ui.print_backgrounds), (30, true));
        assert!(!b.ui.show_ribbon_tab_numbers);
        assert!(b.ui.ribbon_tabs_centered);
        assert!(b.ui.panels_swapped);
        assert_eq!(b.ui.startup_panels, crate::StartupPanels::NavigationOnly);
        assert!(wordcraft_engine::proof::user_dictionary().contains(&"zqxoptionsword".to_string()));

        let junk = br#"{"theme": "dark", "recentCount": "lots", "printBackgrounds": 7, "optionsPane": ["x"], "dark": true,
            "editing": {"measurementUnits": "furlongs", "typingReplacesSelection": false, "marks": {"tabs": "yes", "spaces": true}}}"#;
        let ui = UiState::from_json(junk).unwrap();
        assert_eq!(ui.theme, Appearance::Dark);
        assert_eq!((ui.recent_count, ui.print_backgrounds, ui.options_pane.as_str()), (12, false, "general"));
        assert_eq!(ui.legacy_dark, Some(true));
        assert!(ui.show_ribbon_tab_numbers, "old settings keep the default");
        assert!(!ui.ribbon_tabs_centered, "old settings start at the left (RIBBON.2)");
        let old = UiState::from_json(br#"{"ribbonTabsCentered": true}"#).unwrap();
        assert!(!old.ribbon_tabs_centered, "the old key (saved while centring was the default) is left behind");
        assert!(!ui.panels_swapped, "old settings keep Navigation on the left");
        assert_eq!(ui.startup_panels, crate::StartupPanels::SidePanelOnly, "old settings start with the side panel only");
        let odd = UiState::from_json(br#"{"startupPanels": "everything", "panelsSwapped": true}"#).unwrap();
        assert_eq!((odd.startup_panels, odd.panels_swapped), (crate::StartupPanels::SidePanelOnly, true), "an unknown value is dropped");
        assert_eq!(ui.editing.units, None);
        assert!(!ui.editing.typing_replaces_selection);
        assert!(ui.editing.marks.spaces && !ui.editing.marks.tabs);
        assert!(UiState::from_json(b"[1, 2]").is_none() && UiState::from_json(b"not json").is_none());
    }

    /// The dictionaries folder (#1063) is saved with the settings and searched again after a
    /// restart, before any document is checked.
    #[test]
    fn the_dictionaries_folder_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("wc-ui-dictionaries-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = app();
        a.run("file.options", json!({"dictionariesFolder": dir.to_string_lossy()})).unwrap();
        let saved = serde_json::to_vec(&a.prefs()).unwrap();
        wordcraft_engine::proof::hunspell::set_dictionary_dir(None);
        let mut b = app();
        b.apply_prefs(UiState::from_json(&saved).unwrap());
        assert_eq!(b.session.prefs.dictionaries_folder.as_deref(), Some(dir.to_string_lossy().as_ref()));
        assert_eq!(wordcraft_engine::proof::hunspell::search_dirs(None).first(), Some(&dir), "searched first");
    }

    /// Settings saved before #838 kept the unit under `editing.units` (default inches): a unit
    /// the user chose carries over to `measurementUnits`; inches, junk or a newer value don't.
    #[test]
    fn a_unit_chosen_before_regions_survives_the_rename() {
        let editing = |json: &str| UiState::from_json(format!(r#"{{"editing": {json}}}"#).as_bytes()).unwrap().editing.units;
        assert_eq!(editing(r#"{"units": "centimeters"}"#), Some(Unit::Centimeters));
        assert_eq!(editing(r#"{"units": "picas", "overtype": true}"#), Some(Unit::Picas));
        assert_eq!(editing(r#"{"units": "inches"}"#), None);
        assert_eq!(editing(r#"{"units": "furlongs"}"#), None);
        assert_eq!(editing(r#"{"units": 7}"#), None);
        assert_eq!(editing(r#"{"units": "millimeters", "measurementUnits": "points"}"#), Some(Unit::Points));
        assert_eq!(editing(r#"{"units": "millimeters", "measurementUnits": null}"#), None);
        assert_eq!(editing("{}"), None);
        let mut a = app();
        a.apply_prefs(UiState::from_json(br#"{"editing": {"units": "millimeters"}}"#).unwrap());
        assert_eq!(a.session.units(), Unit::Millimeters);
        // Saved again, it's under the new key.
        let saved = serde_json::to_value(a.prefs()).unwrap();
        assert_eq!(saved["editing"]["measurementUnits"], "millimeters");
    }

    /// `file.options` opens the page at a pane; the pane list switches panes, and their
    /// checkboxes change the settings (#485).
    #[test]
    fn options_panes_open_and_change_settings() {
        let mut a = app();
        a.run("file.options", json!({"pane": "display"})).unwrap();
        assert!(a.ui.backstage);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 1600.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        press(&mut h, "Formatting marks: more settings");
        h.run_steps(3);
        press(&mut h, "Spaces");
        h.run_steps(2);
        assert!(h.state().session.prefs.marks.spaces, "Display › Spaces");
        h.get_by_label("All categories").click();
        h.run_steps(3);
        h.get_by_label("Proofing").click();
        h.run_steps(4);
        assert_eq!(h.state().ui.options_pane, "proofing");
        press(&mut h, "Ignore words in capitals");
        h.run_steps(2);
        assert!(!h.state().session.prefs.ignore_uppercase);
        // #1063: the dictionaries folder and the dictionary each language found, folded away.
        assert!(h.query_by_label("Dictionaries folder:").is_none(), "folded");
        press(&mut h, "Dictionaries folder: more settings");
        h.run_steps(3);
        assert!(h.query_by_label("Dictionaries folder:").is_some());
        assert!(h.query_by_label_contains("Polish: ").is_some(), "the Polish dictionary's line");
        h.get_by_label("All categories").click();
        h.run_steps(3);
        h.get_by_label("Advanced").click();
        h.run_steps(4);
        press(&mut h, "Typing replaces selected text");
        h.run_steps(2);
        assert!(!h.state().session.prefs.typing_replaces_selection);
        // Units moved to Language and Region (OPTS.1).
        h.get_by_label("All categories").click();
        h.run_steps(3);
        h.get_by_label("Language and Region").click();
        h.run_steps(4);
        assert!(h.query_by_label("Measurement units").is_some());
    }

    /// File › Options › General › Show at start (SIDE.2): picking a choice saves it and shows the
    /// panels it names at once.
    #[test]
    fn show_at_start_applies_at_once() {
        let mut a = app();
        a.run("file.options", json!({"pane": "general"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert!(h.query_by_label("Panels at start").is_some());
        let combo = |h: &egui_kittest::Harness<'_, WordApp>, value: &str| {
            h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some(value)).click();
        };
        combo(&h, "Side panel only (default)");
        h.run_steps(3);
        h.get_by_label("Navigation and side panel").click();
        h.run_steps(3);
        assert_eq!(h.state().ui.startup_panels, crate::StartupPanels::Both);
        assert!(h.state().session.view.nav_pane && !crate::panes::right_collapsed(&h.ctx), "both show now");
        combo(&h, "Navigation and side panel");
        h.run_steps(3);
        h.get_by_label("No panels").click();
        h.run_steps(3);
        assert_eq!(h.state().ui.startup_panels, crate::StartupPanels::None);
        assert!(!h.state().session.view.nav_pane && crate::panes::right_collapsed(&h.ctx), "neither shows now");
    }

    /// File › Options › Save › Privacy (#1062): the checkboxes are the document's
    /// `file.privacyOptions` settings, and an undoable change like any other.
    #[test]
    fn save_privacy_checkboxes_set_the_privacy_options() {
        let mut a = app();
        a.run("file.options", json!({"pane": "save"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert!(h.query_by_label("This document").is_some(), "the group is there");
        h.get_by_label("Remove my name when saving").click();
        h.run_steps(4);
        assert!(h.state().session.doc.settings.remove_personal_info);
        assert!(!h.state().session.doc.settings.remove_date_time);
        h.get_by_label("Leave out the date and time of comments and tracked changes when saving").click();
        h.run_steps(4);
        let privacy = h.state_mut().session.run("file.privacy", &json!({})).unwrap();
        assert_eq!(privacy, json!({"removePersonalInfo": true, "removeDateTime": true}));
        h.get_by_label("Remove my name when saving").click();
        h.run_steps(4);
        assert!(!h.state().session.doc.settings.remove_personal_info, "and off again");
    }

    /// OPTS.1: the search box shows the matching settings of every category under "Category ›
    /// Group", and they work there; a word that matches nothing says so.
    #[test]
    fn searching_the_options_finds_settings_in_every_category() {
        let mut a = app();
        a.run("file.options", json!({"pane": "general"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        let search = |h: &mut egui_kittest::Harness<'_, WordApp>, q: &str| {
            h.state_mut().file_panel.windows.query = q.to_string();
            h.run_steps(4);
        };
        search(&mut h, "spaces");
        assert!(h.query_by_label("Display › Document page").is_some(), "under its category and group");
        h.get_by_label("Spaces").click();
        h.run_steps(3);
        assert!(h.state().session.prefs.marks.spaces, "the switch works in the results");
        assert!(h.query_by_label("Horizontal Ruler").is_none(), "only what matches");
        search(&mut h, "font");
        for found in ["Default font", "Embed fonts in the file", "Tell me where to get a document's missing fonts"] {
            assert!(h.query_by_label(found).is_some(), "{found}");
        }
        search(&mut h, "zzqx");
        assert!(h.query_by_label("No settings match. Try another word.").is_some());
        search(&mut h, "");
        assert!(h.query_by_label("User name").is_some(), "back to General");
    }

    /// File › Options › Accessibility › Animation effects: Use system setting (the default), On
    /// or Off, with a line saying what the system's own setting is while it is followed.
    #[test]
    fn animation_effects_is_an_accessibility_option() {
        use crate::theme::Animations;
        let services = Services { animations_enabled: Some(Box::new(|| Some(false))), ..Default::default() };
        let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), services);
        a.run("file.options", json!({"pane": "accessibility"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert_eq!(h.state().ui.animations, Animations::System);
        assert!(h.query_by_label("Animation effects").is_some());
        assert!(h.query_by_label_contains("Your system has animation effects turned off.").is_some());
        assert!(!h.state().animations_on());
        h.get_by_role(egui::accesskit::Role::ComboBox).click();
        h.run_steps(4);
        h.get_by_label("On").click();
        h.run_steps(4);
        assert_eq!(h.state().ui.animations, Animations::On);
        assert!(h.state().animations_on());
        assert!(h.query_by_label_contains("Your system has animation effects turned off.").is_none(), "only said while the system is followed");
    }

    /// File › Options › General › Start-up (#766): the checkbox is the `ui.startScreen` setting, on
    /// the web alone.
    #[test]
    fn general_start_up_turns_the_start_screen_off_and_on() {
        let mut desktop = crate::file_panel::tests::harness(app());
        desktop.state_mut().run("file.options", json!({"pane": "general"})).unwrap();
        desktop.run_steps(4);
        assert!(desktop.query_by_label("When KhianKrub starts").is_some(), "the group is there");
        assert!(desktop.query_by_label("Show the Start screen").is_none(), "but no start screen on the desktop");
        let mut a = crate::tests::web_app();
        a.ui.language = "en".into();
        a.run("file.options", json!({"pane": "general"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert!(h.query_by_label("When KhianKrub starts").is_some(), "the group is there");
        h.get_by_label("Show the Start screen").click();
        h.run_steps(4);
        assert!(!h.state().ui.start_screen, "the checkbox turns it off");
        h.get_by_label("Show the Start screen").click();
        h.run_steps(4);
        assert!(h.state().ui.start_screen, "and on again");
    }

    /// File › Options › Advanced › Editing: the alignment guides checkbox is the
    /// `ui.alignmentGuides` setting.
    #[test]
    fn advanced_alignment_guides_checkbox_turns_snapping_off_and_on() {
        let mut a = app();
        a.run("file.options", json!({"pane": "advanced"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        let label = "Show alignment guides when moving pictures and shapes";
        h.get_by_label(label).click();
        h.run_steps(4);
        assert!(!h.state().ui.alignment_guides, "the checkbox turns them off");
        h.get_by_label(label).click();
        h.run_steps(4);
        assert!(h.state().ui.alignment_guides, "and on again");
    }

    /// #838: in a Polish region the Page Setup margins read `2,54 cm` (the region's unit and
    /// decimal comma), a typed `3,5` or `1 in` is understood, and the Options page shows the
    /// region's unit until the user picks another.
    #[test]
    fn length_fields_follow_the_region() {
        let mut a = app();
        a.run("file.options", json!({"region": "pl-PL"})).unwrap();
        a.run("file.new", json!({})).unwrap();
        assert_eq!(wordcraft_geom::paper_name(a.session.doc.last_section.page_w, a.session.doc.last_section.page_h), Some("A4"));
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(2);
        // The dialog reads the unit when it opens, after a frame has picked up the region.
        h.state_mut().run("ui.dialog", json!({"name": "pageSetup"})).unwrap();
        h.run_steps(4);
        assert_eq!((unit(), decimal()), (Unit::Centimeters, ','));
        assert_eq!(length(72.0), "2,54 cm");
        // A text box shows its value on the box and on the text inside it: count the boxes.
        let boxes =
            h.query_all_by_value("2,54 cm").filter(|n| egui_kittest::kittest::NodeT::accesskit_node(n).role() == egui::accesskit::Role::TextInput);
        assert_eq!(boxes.count(), 4, "four margins in centimetres with a decimal comma");

        h.state_mut().run("file.options", json!({"units": "inches"})).unwrap();
        h.run_steps(4);
        assert_eq!(length(108.0), "1,5\"", "the user's unit, still the region's decimal comma");
        h.state_mut().run("file.options", json!({"units": "auto", "region": "en-US"})).unwrap();
        h.run_steps(4);
        assert_eq!(length(72.0), "2.54 cm", "Automatic is centimetres, in the US too (UNITS.1)");
    }
}
