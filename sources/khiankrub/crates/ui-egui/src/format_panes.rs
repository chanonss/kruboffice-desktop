//! The formatting panes of the right panel: the selection's Text and Paragraph pages, and the
//! document's Page and Design pages. Text and Paragraph are the pane the KrubOffice apps share
//! ([`krub_icons::text_pane`]) with a document's further controls; Page and Design are made of the
//! same controls ([`krub_icons::kit`]). Every control runs the same command as its ribbon button.

use egui::{Color32, Response, Ui, vec2};
use krub_icons::kit::{self, Field, Pic, Pill, Slot};
use krub_icons::text_pane::{self, Action, Align, Doc, DocAction, DocPart, Length, Part, State};
use serde_json::{Value, json};
use wordcraft_doc::Rgb;

use crate::WordApp;
use crate::colors::{Remember, Target};
use crate::numfield::NumField;
use crate::options::MeasureExt;
use crate::ribbon::{border_items, bullet_list_items, columns_items, margins_items, mi, saved_list_items, size_menu, underline_sample};
use crate::widgets::{combo, enabled, menu_enabled};

/// What a field shows when the selection's parts differ.
const MIXED: &str = "–";

fn thai() -> bool {
    crate::i18n::current().code() == "th"
}

/// A section of a pane that folds; open the first time, then as the user left it.
fn section(ui: &mut Ui, id: &str, title: &str, add: impl FnOnce(&mut Ui)) {
    krub_icons::pane_ui::section(ui, egui::Id::new(("format_pane_section", id)), tl!(title), true, add);
}

/// The Text page: font, character formatting, colour and effects.
pub fn text(app: &mut WordApp, ui: &mut Ui) {
    let st = text_state(app);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| text_pane::page(ui, false, &st, &mut Host { app }));
}

/// The Paragraph page: alignment, lists, spacing, indents, borders and text flow.
pub fn paragraph(app: &mut WordApp, ui: &mut Ui) {
    if app.session.doc.para_at(&app.session.sel.focus).is_none() {
        return;
    }
    let st = paragraph_state(app);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| text_pane::page(ui, true, &st, &mut Host { app }));
}

/// The characters of the selection, as the Text page shows them.
fn text_state(app: &mut WordApp) -> State {
    let st = app.session.run("format.state", &json!({})).unwrap_or_default();
    let flag = |k: &str| st.get(k).and_then(Value::as_bool).unwrap_or(false);
    let color = |k: &str| st.get(k).and_then(Value::as_str).and_then(Rgb::parse).map(crate::theme::c32);
    // No colour set reads the same as several colours without this.
    let (ink, highlight) = (color("color"), color("highlight"));
    let color_name = match st.get("color").and_then(Value::as_str) {
        Some("auto") => tl!("Automatic").to_string(),
        Some(_) => ink.map_or(MIXED, |c| kit::color_name(c, thai())).to_string(),
        None => MIXED.to_string(),
    };
    let highlight_name = match highlight {
        Some(c) => named_highlight(c).map_or_else(|| kit::color_name(c, thai()), |h| tl!(h.name())),
        None => tl!("No Color"),
    };
    let underline = st.get("underlineStyle").and_then(Value::as_str).unwrap_or("");
    let known = UNDERLINES.iter().find(|(_, s)| s.eq_ignore_ascii_case(underline));
    let doc = Doc {
        underline: known.filter(|(_, s)| *s != "words").and_then(|(_, s)| crate::line_looks::word_look(s)),
        underline_name: match known {
            Some((name, _)) => tl!(name).to_string(),
            None if flag("underline") => MIXED.to_string(),
            None => tl!("None").to_string(),
        },
        border: flag("border"),
        type_thai: app.session.prefs.autocorrect.thai_digits,
        ..Doc::default()
    };
    State {
        live: true,
        bold: flag("bold"),
        italic: flag("italic"),
        underline: flag("underline"),
        strike: flag("strike"),
        superscript: flag("superscript"),
        subscript: flag("subscript"),
        color: ink,
        color_name,
        highlight,
        highlight_name: highlight_name.to_string(),
        doc: Some(doc),
        ..State::default()
    }
}

/// The paragraph at the caret, as the Paragraph page shows it.
fn paragraph_state(app: &WordApp) -> State {
    use wordcraft_doc::Align as A;
    let Some(p) = app.session.doc.para_at(&app.session.sel.focus) else { return State::default() };
    let rp = app.session.doc.styles.resolve_para(&p.props);
    let lists = wordcraft_engine::cmd::para::list_buttons(&app.session.doc, rp.numbering);
    State {
        live: true,
        align: match rp.align.visual(rp.bidi) {
            A::Left => Some(Align::Left),
            A::Center => Some(Align::Center),
            A::Right => Some(Align::Right),
            A::Justify => Some(Align::Justify),
            A::ThaiDistribute => Some(Align::Thai),
            A::Distribute => None,
        },
        bullets: lists.bullets,
        numbering: lists.numbering,
        doc: Some(Doc {
            multilevel: lists.multilevel,
            flow: [rp.widow_control, rp.keep_next, rp.keep_lines, rp.page_break_before],
            ..Doc::default()
        }),
        ..State::default()
    }
}

/// The underlines offered: name and command value.
const UNDERLINES: [(&str, &str); 7] = [
    ("Single", "single"),
    ("Double", "double"),
    ("Thick", "thick"),
    ("Dotted", "dotted"),
    ("Dashed", "dash"),
    ("Wave", "wave"),
    ("Words only", "words"),
];

/// The highlighter of colour `c`.
fn named_highlight(c: Color32) -> Option<wordcraft_doc::props::Highlight> {
    wordcraft_doc::props::Highlight::ALL.into_iter().find(|h| h.rgb().map(crate::theme::c32) == Some(c))
}

/// The app behind the shared Text and Paragraph pages.
struct Host<'a> {
    app: &'a mut WordApp,
}

/// The command an action runs.
fn command(action: Action) -> (&'static str, Value) {
    let id = match action {
        Action::Grow => "format.growFont",
        Action::Shrink => "format.shrinkFont",
        Action::Clear => "format.clear",
        Action::Bold => "format.bold",
        Action::Italic => "format.italic",
        Action::Underline => "format.underline",
        Action::Strike => "format.strikethrough",
        Action::Superscript => "format.superscript",
        Action::Subscript => "format.subscript",
        Action::FontDialog => "format.fontDialog",
        Action::Align(Align::Left) => "para.alignLeft",
        Action::Align(Align::Center) => "para.alignCenter",
        Action::Align(Align::Right) => "para.alignRight",
        Action::Align(Align::Justify) => "para.justify",
        Action::Align(Align::Thai) => "para.thaiDistribute",
        Action::Outdent => "para.outdent",
        Action::Indent => "para.indent",
        Action::Bullets => "para.bullets",
        Action::Numbering => "para.numbering",
        Action::ParagraphDialog => "para.dialog",
        Action::Doc(DocAction::CharBorder) => "format.border",
        Action::Doc(DocAction::ThaiDigits) => "format.thaiDigits",
        Action::Doc(DocAction::TypeThaiDigits) => "format.typeThaiDigits",
        Action::Doc(DocAction::Multilevel) => "para.multilevel",
        Action::Doc(DocAction::Sort) => "para.sort",
        Action::Doc(DocAction::Flow(i, on)) => {
            let id = ["para.widowControl", "para.keepNext", "para.keepLines", "para.pageBreakBefore"].get(i).copied();
            return (id.unwrap_or(""), json!({"value": on}));
        }
        // A document's pages don't show these.
        Action::ReplaceFonts | Action::Anchor(_) | Action::Tabs => "",
    };
    (id, json!({}))
}

impl text_pane::Host for Host<'_> {
    fn tr(&self, english: &str) -> String {
        // Some names are worded shorter here than on the ribbon.
        crate::i18n::tc("text pane", english).to_string()
    }

    fn can(&self, action: Action) -> bool {
        enabled(self.app, command(action).0)
    }

    fn can_open(&self, part: Part) -> bool {
        let by = match part {
            Part::Case => "format.changeCase",
            Part::FontColor => "format.color",
            Part::Highlight => "format.highlight",
            Part::Spacing => "format.spacing",
            Part::Bullets => "para.bullets",
            Part::Numbering => "para.numbering",
            Part::Doc(DocPart::Underline) => "format.underline",
            Part::Doc(DocPart::Effects) => "format.outline",
            Part::Doc(DocPart::Multilevel) => "para.multilevel",
            Part::Doc(DocPart::Shading) => "para.shading",
            Part::Doc(DocPart::Borders) => borders_command(self.app),
            Part::Font | Part::Size | Part::LineSpacing => return true,
            Part::Columns | Part::Direction | Part::Diagram => return false,
        };
        menu_enabled(self.app, by)
    }

    fn run(&mut self, action: Action) {
        let (id, params) = command(action);
        crate::widgets::run_from_ribbon(self.app, id, params);
    }

    fn menu(&mut self, part: Part, button: &Response) {
        let app = &mut *self.app;
        popup(button, |ui| items(ui, app, part));
    }

    fn length(&mut self, ui: &mut Ui, which: Length, label: egui::Id, width: f32) {
        let Some(p) = self.app.session.doc.para_at(&self.app.session.sel.focus) else { return };
        let rp = self.app.session.doc.styles.resolve_para(&p.props);
        let (command, key, now) = match which {
            Length::Before => ("para.spacing", "before", rp.space_before),
            Length::After => ("para.spacing", "after", rp.space_after),
            Length::Left => ("para.indents", "left", rp.indent_left),
            Length::Right => ("para.indents", "right", rp.indent_right),
            Length::First => ("para.indents", "firstLine", rp.indent_first),
        };
        let spacing = command == "para.spacing";
        let unit = crate::options::unit();
        let k = if spacing { 1.0 } else { unit.pt_per_unit() };
        let mut v = now / k;
        let field = NumField::new(&mut v).max_decimals(2).pane(width, [tl!("Increase"), tl!("Decrease")]);
        let field = if spacing {
            field.speed(1.0).range(0.0..=1584.0).suffix(format!(" {}", tl!("pt")))
        } else {
            field.speed(3.6 / k).range(-792.0 / k..=1584.0 / k).measure(unit)
        };
        if ui.add(field).labelled_by(label).changed() {
            let _ = self.app.run(command, json!({ key: v * k }));
        }
    }

    fn typed(&mut self, ui: &mut Ui, part: Part, width: f32) -> bool {
        match part {
            Part::Font => font_box(ui, self.app, width),
            Part::Size => size_box(ui, self.app, width),
            Part::LineSpacing => line_spacing_box(ui, self.app, width),
            _ => return false,
        }
        true
    }

    fn context(&mut self, action: Action, control: &Response) {
        let id = command(action).0;
        crate::widgets::command_menu(control, self.app, id);
    }
}

fn borders_command(app: &WordApp) -> &'static str {
    if enabled(app, "table.borders") { "table.borders" } else { "para.borders" }
}

/// The font box, which is typed in and lists the matching families.
fn font_box(ui: &mut Ui, app: &mut WordApp, width: f32) {
    let st = app.session.run("format.state", &json!({})).unwrap_or_default();
    let font = st.get("font").and_then(Value::as_str).unwrap_or("").to_string();
    let warning = app.font_box_warning(&font);
    let font = app.previews.font_shown(&font);
    let families = app.previews.families();
    let preview = app.previews.font_preview_fn();
    let picked = crate::widgets::font_combo_warned(ui, "pane_font", width, &font, &families, Some(&*preview), warning.as_deref());
    if let Some(f) = picked {
        let _ = if f == crate::widgets::ADD_FONT {
            app.run("font.add", json!({}))
        } else if f == crate::widgets::LOAD_SYSTEM_FONTS {
            app.run("font.loadSystem", json!({}))
        } else {
            let f = app.previews.font_stored(&f);
            app.run("format.font", json!({"name": f}))
        };
    }
}

/// A number without a ".0" it doesn't need.
fn plain(v: f64) -> String {
    if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") }
}

fn size_box(ui: &mut Ui, app: &mut WordApp, width: f32) {
    let st = app.session.run("format.state", &json!({})).unwrap_or_default();
    let size = st.get("size").and_then(Value::as_f64).map(plain).unwrap_or_default();
    let sizes: Vec<String> = wordcraft_engine::cmd::format::SIZES.iter().map(|s| plain(f64::from(*s))).collect();
    if let Some(v) = combo(ui, "pane_size", width, &size, &sizes, None)
        && let Ok(x) = v.trim().parse::<f64>()
    {
        let _ = app.run("format.size", json!({"size": x}));
    }
}

fn line_spacing_box(ui: &mut Ui, app: &mut WordApp, width: f32) {
    use wordcraft_doc::props::LineSpacing as L;
    let Some(p) = app.session.doc.para_at(&app.session.sel.focus) else { return };
    let line = match app.session.doc.styles.resolve_para(&p.props).line_spacing {
        L::Multiple(m) => format!("{m}"),
        L::AtLeast(p) => format!("≥ {p} {}", tl!("pt")),
        L::Exactly(p) => format!("{p} {}", tl!("pt")),
    };
    let items = ["1", "1.15", "1.5", "2", "2.5", "3"].map(str::to_string);
    if let Some(v) = combo(ui, "pane_line_spacing", width, &line, &items, None)
        && let Ok(x) = v.trim().parse::<f64>()
    {
        let _ = app.run("para.lineSpacing", json!({"value": x}));
    }
}

/// What the menu of `part` offers.
fn items(ui: &mut Ui, app: &mut WordApp, part: Part) {
    let theme = |app: &WordApp| app.session.doc.settings.theme_colors.clone();
    match part {
        Part::Case => {
            for (label, mode) in [
                ("Sentence case.", "sentence"),
                ("lowercase", "lower"),
                ("UPPERCASE", "upper"),
                ("Capitalize Each Word", "title"),
                ("tOGGLE cASE", "toggle"),
            ] {
                mi(ui, app, label, "format.changeCase", json!({"mode": mode}));
            }
        }
        Part::Spacing => {
            for (label, points) in [("Very Tight", -1.5), ("Tight", -0.5), ("Normal", 0.0), ("Loose", 1.0), ("Very Loose", 3.0)] {
                mi(ui, app, label, "format.spacing", json!({"points": points}));
            }
        }
        Part::FontColor => {
            crate::colors::plain_item(ui, app, "Automatic", "format.color", json!({"color": "auto"}));
            let theme = theme(app);
            crate::colors::menu(ui, app, &theme, Target::cmd("format.color").remember(Remember::FontColor));
        }
        Part::Highlight => highlights(ui, app),
        Part::Bullets => {
            for c in ["•", "○", "▪", "◆", "✓", "–"] {
                // The tick as every font of ours has it; the list gets the one it always got.
                if kit::list_row(ui, if c == "✓" { "✔" } else { c }, None, false).clicked() {
                    let _ = app.run("para.bullets", json!({"kind": c}));
                    ui.close();
                }
            }
            mi(ui, app, "None", "para.bullets", json!({"off": true}));
            bullet_list_items(ui, app);
        }
        Part::Numbering => {
            let numbering = |ui: &mut Ui, app: &mut WordApp, kinds: &[(&str, &str)]| {
                for (label, kind) in kinds {
                    mi(ui, app, label, "para.numbering", json!({"kind": kind}));
                }
                ui.separator();
            };
            numbering(ui, app, &[("1. 2. 3.", "numbered"), ("1) 2) 3)", "numberedParen"), ("A. B. C.", "upperLetter"), ("a) b) c)", "lowerLetter")]);
            numbering(ui, app, &[("๑. ๒. ๓.", "thaiNumbers"), ("ก. ข. ค.", "thaiLetters"), ("หนึ่ง. สอง. สาม.", "thaiCounting")]);
            mi(ui, app, "Restart at 1", "para.restartNumbering", json!({}));
            mi(ui, app, "None", "para.numbering", json!({"off": true}));
        }
        Part::Doc(DocPart::Multilevel) => {
            for (label, kind) in
                [("1. 1.1. 1.1.1.", "legal"), ("I. A. 1. a.", "outline"), ("๑. ๑.๑. ๑.๑.๑.", "thaiLegal"), ("๑. ก. (๑) (ก)", "thaiOutline")]
            {
                mi(ui, app, label, "para.multilevel", json!({"kind": kind}));
            }
            saved_list_items(ui, app);
        }
        Part::Doc(DocPart::Underline) => {
            for (label, style) in UNDERLINES {
                if style == "words" {
                    mi(ui, app, label, "format.underline", json!({"style": style}));
                } else {
                    underline_sample(ui, app, label, style);
                }
            }
        }
        Part::Doc(DocPart::Effects) => {
            for (label, id) in [
                ("Outline", "format.outline"),
                ("Shadow", "format.shadow"),
                ("Small Caps", "format.smallCaps"),
                ("All Caps", "format.allCaps"),
                ("Double Strikethrough", "format.doubleStrikethrough"),
            ] {
                mi(ui, app, label, id, json!({}));
            }
        }
        Part::Doc(DocPart::Shading) => {
            crate::colors::plain_item(ui, app, "No Color", "para.shading", json!({"color": null}));
            let theme = theme(app);
            crate::colors::menu(ui, app, &theme, Target::cmd("para.shading").remember(Remember::Shading));
        }
        Part::Doc(DocPart::Borders) => border_items(ui, app),
        Part::Font | Part::Size | Part::LineSpacing | Part::Columns | Part::Direction | Part::Diagram => {}
    }
}

/// The highlighters, each with its colour.
fn highlights(ui: &mut Ui, app: &mut WordApp) {
    use wordcraft_doc::props::Highlight;
    let pick = |ui: &mut Ui, app: &mut WordApp, h: Highlight| {
        if h != Highlight::None {
            app.canvas.last_highlight = h.ooxml().to_string();
        }
        let _ = app.run("format.highlight", json!({"color": h.ooxml()}));
        ui.close();
    };
    if kit::menu_item(ui, Pic::Draw(&|ui, r, _| krub_icons::swatch::dot(ui, r, None)), tl!("No Color"), false).clicked() {
        pick(ui, app, Highlight::None);
    }
    let now = crate::colors::highlight_now(app);
    for h in Highlight::ALL {
        let Some(c) = h.rgb().map(crate::theme::c32) else { continue };
        if kit::menu_item(ui, Pic::Draw(&|ui, r, _| krub_icons::swatch::dot(ui, r, Some(c))), tl!(h.name()), now == Some(h)).clicked() {
            pick(ui, app, h);
        }
    }
}

/// The menu of `button`: as wide as it, or as its items need.
fn popup(button: &Response, add: impl FnOnce(&mut Ui)) {
    let w = button.rect.width().max(200.0);
    egui::Popup::menu(button).width(w).show(|ui| {
        ui.set_min_width(w);
        add(ui);
    });
}

/// A row whose field shows what is set now and opens a menu; `id` decides whether it can.
fn menu_row(
    ui: &mut Ui,
    app: &mut WordApp,
    (label, name): (&str, &str),
    shown: &str,
    swatch: Option<Color32>,
    id: &str,
    menu: impl FnOnce(&mut Ui, &mut WordApp),
) {
    let on = menu_enabled(app, id);
    let r = kit::row(ui, tl!(label), |ui, _, w| {
        let mut field = Field::new(tl!(name), shown).width(w);
        if swatch.is_some() {
            field = field.swatch(swatch);
        }
        ui.add_enabled(on, |ui: &mut Ui| field.show(ui))
    });
    let r = if label == name { r } else { r.on_hover_text(tl!(name)) };
    if on {
        popup(&r, |ui| menu(ui, app));
    }
}

/// A pill of a grid that runs `id`; `label` may be short for `name`.
fn pill(ui: &mut Ui, app: &mut WordApp, icon: &str, (label, name): (&str, &str), id: &str, w: f32) {
    let on = enabled(app, id);
    let r = ui.add_enabled(on, |ui: &mut Ui| Pill::new(tl!(label)).name(tl!(name)).icon(icon).width(w).show(ui));
    let r = if label == name { r } else { r.on_hover_text(tl!(name)) };
    crate::widgets::command_menu(&r, app, id);
    if r.clicked() {
        crate::widgets::run_from_ribbon(app, id, json!({}));
    }
}

/// A pill of a grid that opens a menu.
fn pill_menu(ui: &mut Ui, app: &mut WordApp, icon: &str, (label, name): (&str, &str), id: &str, w: f32, menu: impl FnOnce(&mut Ui, &mut WordApp)) {
    let on = menu_enabled(app, id);
    let r = ui.add_enabled(on, |ui: &mut Ui| Pill::new(tl!(label)).name(tl!(name)).icon(icon).menu().width(w).show(ui));
    let r = if label == name { r } else { r.on_hover_text(tl!(name)) };
    if on {
        popup(&r, |ui| menu(ui, app));
    }
}

/// The Page page: paper, margins, columns and breaks, header and footer.
pub fn page(app: &mut WordApp, ui: &mut Ui) {
    let sect = wordcraft_engine::cmd::page::sect(&app.session);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        section(ui, "paper", "Paper", |ui| {
            let paper = wordcraft_geom::paper_name(sect.page_w, sect.page_h).map_or(tl!("Custom"), |n| tl!(n));
            menu_row(ui, app, ("Size", "Size"), paper, None, "layout.size", size_menu);
            let on = enabled(app, "layout.orientation");
            let slots =
                [("Portrait", !sect.landscape), ("Landscape", sect.landscape)].map(|(l, now)| Slot { enabled: on, ..Slot::text(tl!(l), now) });
            let picked = kit::row(ui, tl!("Orientation"), |ui, _, w| kit::strip(ui, egui::Id::new("page_orientation"), w, &slots));
            if let Some(i) = picked {
                let _ = app.run("layout.orientation", json!({"value": if i == 0 { "portrait" } else { "landscape" }}));
            }
            let can = enabled(app, "ui.rotatePage");
            let label = tl!(crate::rotate_page::label(app));
            let rotate = Pill::new(label)
                .pic(Pic::Draw(&|ui, r, ink| crate::icons::paint(ui.painter(), r, "rotatePage", ink, ink)))
                .centred()
                .on(crate::rotate_page::asking(app))
                .width(ui.available_width());
            let r = ui.add_enabled(can, |ui: &mut Ui| rotate.show(ui));
            let r = r.on_hover_text(tl!("Turns only the page the cursor is on; the other pages stay as they are"));
            if r.clicked() {
                crate::widgets::run_from_ribbon(app, "ui.rotatePage", json!({}));
            }
        });
        let unit = crate::options::unit();
        let k = unit.pt_per_unit();
        section(ui, "margins", "Margins", |ui| {
            let mirrored = app.session.doc.settings.mirror_margins;
            let preset = match wordcraft_engine::cmd::page::margins_preset_at(&app.session) {
                Some("normal") => "Normal",
                Some("narrow") => "Narrow",
                Some("moderate") => "Moderate",
                Some("wide") => "Wide",
                Some("office2003") => "Office 2003 Default",
                Some("mirrored") => "Mirrored",
                _ if mirrored => "Mirrored",
                _ => "Custom",
            };
            menu_row(ui, app, ("Preset", "Margins"), tl!(preset), None, "layout.margins", margins_items);
            for (label, key, value) in [
                ("Top", "top", sect.margin_top),
                ("Bottom", "bottom", sect.margin_bottom),
                ("Left", "left", sect.margin_left),
                ("Right", "right", sect.margin_right),
            ] {
                let mut v = value / k;
                let changed = kit::row(ui, tl!(label), |ui, id, w| {
                    let field = NumField::new(&mut v).speed(3.6 / k).range(0.0..=1584.0 / k).measure(unit).max_decimals(2);
                    ui.add(field.pane(w, [tl!("Increase"), tl!("Decrease")])).labelled_by(id).changed()
                });
                if changed {
                    let _ = app.run("layout.margins", json!({ key: v * k }));
                }
            }
        });
        section(ui, "columns", "Columns & Breaks", |ui| {
            let columns = match wordcraft_engine::cmd::page::columns_preset_at(&app.session) {
                Some("one") => "One",
                Some("two") => "Two",
                Some("three") => "Three",
                Some("left") => "Left",
                Some("right") => "Right",
                _ => "Custom",
            };
            menu_row(ui, app, ("Columns", "Columns"), tl!(columns), None, "layout.columns", columns_items);
            let w = ui.available_width();
            pill_menu(ui, app, "breaks", ("Breaks", "Breaks"), "layout.break", w, crate::ribbon::break_items);
        });
        section(ui, "hf", "Header & Footer", |ui| {
            let w = kit::col_w(ui, 2);
            kit::grid(ui, |ui| {
                pill(ui, app, "header", ("Edit Header", "Edit Header"), "insert.header", w);
                pill(ui, app, "footer", ("Edit Footer", "Edit Footer"), "insert.footer", w);
            });
            let mut first = sect.title_page;
            if kit::check(ui, &mut first, tl!("Different first page")).changed() {
                let _ = app.run("layout.differentFirstPage", json!({"value": first}));
            }
        });
        ui.add_space(8.0);
        if Pill::new(tl!("Page Setup…")).centred().show(ui).clicked() {
            let _ = app.run("ui.dialog", json!({"name": "pageSetup"}));
        }
    });
}

/// The document's theme colours as a theme of `THEMES` has them, if one does.
fn theme_colors_now(app: &WordApp) -> Option<&'static str> {
    let accent = app.session.doc.settings.theme_colors.get(4)?;
    wordcraft_engine::cmd::design::THEMES.iter().find(|t| t.3.first() == Some(accent)).map(|t| t.0)
}

/// The Design page: the theme, the document's style set and the page background.
pub fn design(app: &mut WordApp, ui: &mut Ui) {
    use wordcraft_engine::cmd::design::THEMES;
    let settings = app.session.doc.settings.clone();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        section(ui, "theme", "Theme", |ui| {
            let theme = THEMES.iter().find(|t| t.0 == settings.theme_name).map_or(settings.theme_name.as_str(), |t| tl!(t.0));
            menu_row(ui, app, ("Themes", "Themes"), theme, None, "design.themes", |ui, app| {
                for (name, _, _, colors) in THEMES {
                    themed(ui, app, name, tl!(name), colors, settings.theme_name == *name, "design.theme");
                }
            });
            let now = theme_colors_now(app);
            let accent = settings.theme_colors.get(4).copied().map(crate::theme::c32);
            menu_row(ui, app, ("Colors", "Theme Colors"), now.map_or(tl!("Custom"), |n| tl!(n)), accent, "design.themeColors", |ui, app| {
                for (name, _, _, colors) in THEMES {
                    themed(ui, app, name, tl!(name), colors, now == Some(*name), "design.themeColors");
                }
            });
            let fonts = if settings.major_font == settings.minor_font {
                settings.major_font.clone()
            } else {
                format!("{} / {}", settings.major_font, settings.minor_font)
            };
            menu_row(ui, app, ("Fonts", "Theme Fonts"), &fonts, None, "design.themeFonts", |ui, app| {
                for (name, h, b, _) in THEMES {
                    crate::ribbon::mi_text(ui, app, &format!("{}: {h} / {b}", tl!(name)), "design.themeFonts", json!({"heading": h, "body": b}));
                }
            });
        });
        section(ui, "styleSet", "Style Set", |ui| {
            let w = kit::col_w(ui, 3);
            kit::grid(ui, |ui| {
                for name in crate::previews::STYLE_SETS {
                    crate::previews::style_set_tile(app, ui, name, vec2(w, 76.0));
                }
            });
            let para = &app.session.doc.styles.default_para;
            let spacing = wordcraft_engine::cmd::design::paragraph_spacing_at(para);
            let shown = spacing.map_or(tl!("Custom"), crate::ribbon::paragraph_spacing_name);
            let names = ("Paragraph Spacing", "Paragraph Spacing");
            menu_row(ui, app, names, shown, None, "design.paragraphSpacing", crate::ribbon::paragraph_spacing_items);
            let w = kit::col_w(ui, 2);
            kit::grid(ui, |ui| {
                pill(ui, app, "effectsDesign", ("Effects", "Effects"), "design.effects", w);
                pill(ui, app, "setDefault", ("Make Default", "Set as Default"), "design.setDefault", w);
            });
        });
        section(ui, "background", "Page Background", |ui| {
            let w = kit::col_w(ui, 2);
            kit::grid(ui, |ui| {
                pill_menu(ui, app, "watermark", ("Watermark", "Watermark"), "design.watermark", w, crate::ribbon::watermark_menu);
                let secrecy = ("Secrecy", "Secrecy and Urgency");
                pill_menu(ui, app, "protect", secrecy, "design.officialMarks", w, crate::ribbon::official_marks_menu);
                pill_menu(ui, app, "pageColor", ("Page Color", "Page Color"), "design.pageColor", w, |ui, app| {
                    crate::colors::plain_item(ui, app, "No Color", "design.pageColor", json!({"color": null}));
                    let theme = app.session.doc.settings.theme_colors.clone();
                    crate::colors::menu(ui, app, &theme, Target::cmd("design.pageColor"));
                });
                pill(ui, app, "pageBorders", ("Page Borders…", "Page Borders"), "design.pageBorders", w);
            });
        });
    });
}

/// A theme in a menu, with its colours; a pick runs `id` with its name.
fn themed(ui: &mut Ui, app: &mut WordApp, name: &str, label: &str, colors: &[Rgb], on: bool, id: &str) {
    let colors: Vec<Color32> = colors.iter().map(|c| crate::theme::c32(*c)).collect();
    let live = enabled(app, id);
    let r = ui.add_enabled_ui(live, |ui| kit::menu_item(ui, Pic::Draw(&|ui, r, _| krub_icons::swatch::slices(ui, r, &colors)), label, on)).inner;
    if r.clicked() {
        crate::widgets::run_from_ribbon(app, id, json!({"name": name}));
        ui.close();
    }
}
