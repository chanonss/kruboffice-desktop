//! The Text pane of the KrubOffice apps: a Text page (font, style, colour) and a Paragraph page
//! (alignment, lists, spacing). The app gives what the selection has as a [`State`], runs the
//! [`Action`]s, and opens its own menu or palette on the control of each [`Part`], so a list of
//! fonts or colours stays the app's.

use egui::{Color32, Response, Ui};

use crate::kit::{self, Field, Pic, Pill, Slot};
use crate::line_style::Look;
use crate::pane_ui::{self, Segment};

/// The English texts the module shows, for the apps' translation tables.
pub const NAMES: [&str; 54] = [
    "{name} options",
    "Text",
    "Paragraph",
    "Select text or a text box first",
    "Font",
    "Font Size",
    "Increase Font Size",
    "Decrease Font Size",
    "Clear All Formatting",
    "Style",
    "Bold",
    "Italic",
    "Underline",
    "Strikethrough",
    "Superscript",
    "Subscript",
    "Spacing",
    "Character Spacing",
    "Case",
    "Change Case",
    "Color",
    "Font Color",
    "Highlight",
    "Text Highlight Color",
    "Font…",
    "Replace Fonts…",
    "Alignment",
    "Horizontal",
    "Vertical",
    "Align Left",
    "Center",
    "Align Right",
    "Justify",
    "Thai Distribution",
    "Top",
    "Middle",
    "Bottom",
    "Lists",
    "Bullets",
    "Numbering",
    "Decrease Level",
    "Increase Level",
    "Decrease List Level",
    "Increase List Level",
    "Line spacing",
    "Line Spacing",
    "Columns",
    "Direction",
    "Text Direction",
    "More",
    "Diagram",
    "Convert to Diagram",
    "Tabs…",
    "Paragraph…",
];

/// The further English texts of a document's pages ([`State::doc`]).
pub const DOC_NAMES: [&str; 26] = [
    "Underline Style",
    "Effects",
    "Text Effects and Typography",
    "Border",
    "Character Border",
    "Thai Digits",
    "Type Thai Digits",
    "Multilevel",
    "Multilevel List",
    "Sort",
    "Decrease Indent",
    "Increase Indent",
    "Before",
    "After",
    "Indents",
    "Left",
    "Right",
    "First line",
    "Shading",
    "Borders",
    "Borders & Shading",
    "Text Flow",
    "Widow/Orphan control",
    "Keep with next",
    "Keep lines together",
    "Page break before",
];

/// What a field shows while nothing is selected.
const NOTHING: &str = "–";

/// Something the pane does by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Grow,
    Shrink,
    Clear,
    Bold,
    Italic,
    Underline,
    Strike,
    Superscript,
    Subscript,
    FontDialog,
    ReplaceFonts,
    Align(Align),
    Anchor(Anchor),
    Outdent,
    Indent,
    /// Puts a bulleted list on or takes it off.
    Bullets,
    Numbering,
    Tabs,
    ParagraphDialog,
    /// Only a document has it.
    Doc(DocAction),
}

/// What only a document's pages do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocAction {
    CharBorder,
    ThaiDigits,
    /// The digits typed from now on.
    TypeThaiDigits,
    /// Puts a multilevel list on or takes it off.
    Multilevel,
    Sort,
    /// Turns a rule of [`FLOW`] on or off.
    Flow(usize, bool),
}

/// The text flow rules, as [`Doc::flow`] and [`DocAction::Flow`] count them.
pub const FLOW: [&str; 4] = ["Widow/Orphan control", "Keep with next", "Keep lines together", "Page break before"];

/// A length of the paragraph that is typed in, as [`Doc::lengths`] counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Before,
    After,
    Left,
    Right,
    First,
}

/// Across the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
    Thai,
}

/// Up and down in the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Top,
    Middle,
    Bottom,
}

/// A control that opens a list, a menu or a palette of the app's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Font,
    Size,
    Spacing,
    Case,
    FontColor,
    Highlight,
    Bullets,
    Numbering,
    LineSpacing,
    Columns,
    Direction,
    Diagram,
    /// Only a document has it.
    Doc(DocPart),
}

/// The menus only a document's pages have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocPart {
    Underline,
    Effects,
    Multilevel,
    Shading,
    Borders,
}

/// What a document's pages show besides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    /// The underline drawn, or its name where it is no line of ours.
    pub underline: Option<Look>,
    pub underline_name: String,
    pub border: bool,
    pub type_thai: bool,
    pub multilevel: bool,
    pub flow: [bool; 4],
}

/// What the selection has. The texts are as the fields show them, already translated.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Some text, or an object that can hold text, is selected.
    pub live: bool,
    pub font: String,
    pub size: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub superscript: bool,
    pub subscript: bool,
    /// The colour and its name; `None` when there is none.
    pub color: Option<Color32>,
    pub color_name: String,
    pub highlight: Option<Color32>,
    pub highlight_name: String,
    pub align: Option<Align>,
    pub anchor: Option<Anchor>,
    pub bullets: bool,
    pub numbering: bool,
    pub line_spacing: String,
    pub columns: String,
    pub direction: String,
    /// A document's pages: no columns or box alignment, but indents, borders and text flow.
    pub doc: Option<Doc>,
}

/// The app behind the pane.
pub trait Host {
    fn tr(&self, english: &str) -> String;
    fn can(&self, action: Action) -> bool;
    fn can_open(&self, part: Part) -> bool;
    fn run(&mut self, action: Action);
    /// Shows the menu of `part` on its control, `button`, when that is open.
    fn menu(&mut self, part: Part, button: &Response);
    /// Draws the number box of a length of the paragraph, `width` across, and sets what is typed:
    /// the units are the app's. `label` is the id of the row's label.
    fn length(&mut self, _ui: &mut Ui, _which: Length, _label: egui::Id, _width: f32) {}
    /// Draws the field of `part`, `width` across, for an app whose field is typed in; `false` leaves
    /// it to the pane.
    fn typed(&mut self, _ui: &mut Ui, _part: Part, _width: f32) -> bool {
        false
    }
    /// The menu under the right button of `action`'s control.
    fn context(&mut self, _action: Action, _control: &Response) {}
}

/// The pane: its tabs, then the page `tab` (0 Text, 1 Paragraph), which a click on a tab changes.
pub fn show(ui: &mut Ui, tab: &mut usize, st: &State, host: &mut dyn Host) {
    let tabs = [("font-color", "Text"), ("align-left", "Paragraph")].map(|(icon, label)| Segment { icon, label: host.tr(label) });
    pane_ui::segmented_at(ui, pane_ui::id("text_pane_tabs"), &tabs, tab);
    page(ui, *tab == 1, st, host);
}

/// One page without the tabs, for an app that has more of them: Text, or `paragraph`.
pub fn page(ui: &mut Ui, paragraph: bool, st: &State, host: &mut dyn Host) {
    if !st.live {
        kit::caption(ui, &host.tr("Select text or a text box first"));
    }
    match (&st.doc, paragraph) {
        (_, false) => text(ui, st, host),
        (None, true) => self::paragraph(ui, st, host),
        (Some(doc), true) => doc_paragraph(ui, st, doc, host),
    }
}

fn section(ui: &mut Ui, host: &mut dyn Host, title: &str, add: impl FnOnce(&mut Ui, &mut dyn Host)) {
    let name = host.tr(title);
    pane_ui::section(ui, pane_ui::id(("text_pane_section", title)), &name, true, |ui| add(ui, host));
}

/// A strip of icons `(icon, name, on, action)`.
fn icons(ui: &mut Ui, host: &mut dyn Host, id: &str, width: f32, items: &[(&str, &str, bool, Action)]) {
    let names: Vec<String> = items.iter().map(|i| host.tr(i.1)).collect();
    let slots: Vec<Slot> = items
        .iter()
        .zip(&names)
        .map(|((icon, _, on, action), name)| Slot { enabled: host.can(*action), ..Slot::icon(Pic::Named(icon), name, *on) })
        .collect();
    let mut context = |i: usize, r: &Response| {
        if let Some(item) = items.get(i) {
            host.context(item.3, r);
        }
    };
    let clicked = kit::strip_with(ui, pane_ui::id(("text_pane_strip", id)), width, &slots, &mut context);
    if let Some((_, _, _, action)) = clicked.and_then(|i| items.get(i)) {
        host.run(*action);
    }
}

/// A pill `width` across showing `label`, called `name` in full, with the looks `dress` gives it.
fn pill(
    ui: &mut Ui,
    host: &dyn Host,
    (label, name): (&str, &str),
    width: f32,
    enabled: bool,
    dress: impl for<'a> FnOnce(Pill<'a>) -> Pill<'a>,
) -> Response {
    let (label, name) = (host.tr(label), host.tr(name));
    let look = dress(Pill::new(&label).name(&name).width(width));
    let r = ui.add_enabled(enabled, |ui: &mut Ui| look.show(ui));
    if label == name { r } else { r.on_hover_text(name) }
}

/// A pill that opens the menu of `part`.
fn menu(ui: &mut Ui, host: &mut dyn Host, part: Part, icon: &'static str, names: (&str, &str), on: bool, width: f32) {
    let enabled = host.can_open(part);
    let r = pill(ui, host, names, width, enabled, |p| p.icon(icon).menu().on(on));
    if enabled {
        host.menu(part, &r);
    }
}

/// A pill that does `action`, whose chevron opens the menu of `part` (owner, 2026-12-23: the same
/// as the ribbon's buttons with a chevron).
fn split(ui: &mut Ui, host: &mut dyn Host, (part, action): (Part, Action), icon: &'static str, names: (&str, &str), on: bool, width: f32) {
    let enabled = host.can_open(part);
    let (label, name) = (host.tr(names.0), host.tr(names.1));
    let options = host.tr("{name} options").replace("{name}", &name);
    let mut chevron = None;
    let main = ui.add_enabled(enabled, |ui: &mut Ui| {
        let (main, arrow) = Pill::new(&label).name(&name).icon(icon).on(on).width(width).show_split(ui, &options);
        chevron = Some(arrow);
        main
    });
    let main = if label == name { main } else { main.on_hover_text(&name) };
    host.context(action, &main);
    if main.clicked() {
        host.run(action);
    }
    if let Some(arrow) = chevron.filter(|_| enabled) {
        host.menu(part, &arrow);
    }
}

/// A pill that does `action`; without a picture its label is in the middle.
fn button(ui: &mut Ui, host: &mut dyn Host, action: Action, icon: Option<&'static str>, names: (&str, &str), width: f32) {
    toggle(ui, host, action, icon, names, false, width);
}

/// A [`button`] that is gold while it is `on`.
fn toggle(ui: &mut Ui, host: &mut dyn Host, action: Action, icon: Option<&'static str>, names: (&str, &str), on: bool, width: f32) {
    let enabled = host.can(action);
    let r = pill(ui, host, names, width, enabled, |p| match icon {
        Some(i) => p.icon(i).on(on),
        None => p.centred().on(on),
    });
    host.context(action, &r);
    if r.clicked() {
        host.run(action);
    }
}

/// What a field shows: its text and, on a colour field, the colour.
type Shown<'a> = (&'a str, Option<Option<Color32>>);

/// A field that opens the menu of `part`: a dash while nothing is selected.
fn field(ui: &mut Ui, host: &mut dyn Host, st: &State, part: Part, name: &str, (text, swatch): Shown, width: f32) -> Response {
    let (enabled, name) = (host.can_open(part), host.tr(name));
    let mut look = Field::new(&name, if st.live { text } else { NOTHING }).width(width);
    if let Some(color) = swatch.filter(|_| st.live) {
        look = look.swatch(color);
    }
    let r = ui.add_enabled(enabled, |ui: &mut Ui| look.show(ui));
    if enabled {
        host.menu(part, &r);
    }
    r
}

/// A [`field`] in a row called `label`, which is short for `name`.
fn row(ui: &mut Ui, host: &mut dyn Host, st: &State, part: Part, (label, name): (&str, &str), shown: Shown) {
    let (label, full) = (host.tr(label), host.tr(name));
    kit::row(ui, &label, |ui, id, w| {
        let r = field(ui, host, st, part, name, shown, w);
        // Assistive technology reads the full name: the label's when that is it.
        if label == full { r.labelled_by(id) } else { r.on_hover_text(&full) }
    });
}

fn text(ui: &mut Ui, st: &State, host: &mut dyn Host) {
    section(ui, host, "Font", |ui, host| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = kit::GAP;
            let size = 66.0;
            let font = (ui.available_width() - size - kit::GAP).max(60.0);
            if !host.typed(ui, Part::Font, font) {
                field(ui, host, st, Part::Font, "Font", (&st.font, None), font);
            }
            if !host.typed(ui, Part::Size, size) {
                field(ui, host, st, Part::Size, "Font Size", (&st.size, None), size);
            }
        });
        let w = ui.available_width();
        icons(
            ui,
            host,
            "size",
            w,
            &[
                ("font-grow", "Increase Font Size", false, Action::Grow),
                ("font-shrink", "Decrease Font Size", false, Action::Shrink),
                ("clear-formatting", "Clear All Formatting", false, Action::Clear),
            ],
        );
    });
    section(ui, host, "Style", |ui, host| {
        let w = ui.available_width();
        icons(
            ui,
            host,
            "style",
            w,
            &[
                ("bold", "Bold", st.bold, Action::Bold),
                ("italic", "Italic", st.italic, Action::Italic),
                ("underline", "Underline", st.underline, Action::Underline),
                ("strikethrough", "Strikethrough", st.strike, Action::Strike),
                ("superscript", "Superscript", st.superscript, Action::Superscript),
                ("subscript", "Subscript", st.subscript, Action::Subscript),
            ],
        );
        if let Some(doc) = &st.doc {
            let (name, label) = (host.tr("Underline Style"), host.tr("Underline"));
            let part = Part::Doc(DocPart::Underline);
            let enabled = host.can_open(part);
            kit::row(ui, &label, |ui, _, w| {
                let look = Field::new(&name, &doc.underline_name).line(doc.underline).width(w);
                let r = ui.add_enabled(enabled, |ui: &mut Ui| look.show(ui)).on_hover_text(&name);
                if enabled {
                    host.menu(part, &r);
                }
            });
        }
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            menu(ui, host, Part::Spacing, "char-spacing", ("Spacing", "Character Spacing"), false, w);
            menu(ui, host, Part::Case, "change-case", ("Case", "Change Case"), false, w);
        });
    });
    section(ui, host, "Color", |ui, host| {
        row(ui, host, st, Part::FontColor, ("Font Color", "Font Color"), (&st.color_name, Some(st.color)));
        row(ui, host, st, Part::Highlight, ("Highlight", "Text Highlight Color"), (&st.highlight_name, Some(st.highlight)));
    });
    if let Some(doc) = &st.doc {
        section(ui, host, "Effects", |ui, host| {
            let w = kit::col_w(ui, 2);
            let act = Action::Doc;
            kit::grid(ui, |ui| {
                menu(ui, host, Part::Doc(DocPart::Effects), "effects", ("Effects", "Text Effects and Typography"), false, w);
                toggle(ui, host, act(DocAction::CharBorder), Some("charborder"), ("Border", "Character Border"), doc.border, w);
                button(ui, host, act(DocAction::ThaiDigits), Some("thaiDigits"), ("Thai Digits", "Thai Digits"), w);
                let typing = ("Type Thai Digits", "Type Thai Digits");
                toggle(ui, host, act(DocAction::TypeThaiDigits), Some("typeThaiDigits"), typing, doc.type_thai, w);
            });
        });
        ui.add_space(8.0);
        let w = ui.available_width();
        button(ui, host, Action::FontDialog, None, ("Font…", "Font…"), w);
        return;
    }
    ui.add_space(8.0);
    let w = kit::col_w(ui, 2);
    kit::grid(ui, |ui| {
        button(ui, host, Action::FontDialog, None, ("Font…", "Font…"), w);
        button(ui, host, Action::ReplaceFonts, None, ("Replace Fonts…", "Replace Fonts…"), w);
    });
}

/// The slots of the alignment strip.
fn across(st: &State) -> [(&'static str, &'static str, bool, Action); 5] {
    [
        ("align-left", "Align Left", Align::Left),
        ("align-center", "Center", Align::Center),
        ("align-right", "Align Right", Align::Right),
        ("justify", "Justify", Align::Justify),
        ("thai-distribution", "Thai Distribution", Align::Thai),
    ]
    .map(|(icon, name, a)| (icon, name, st.align == Some(a), Action::Align(a)))
}

/// The paragraph of a document.
fn doc_paragraph(ui: &mut Ui, st: &State, doc: &Doc, host: &mut dyn Host) {
    section(ui, host, "Alignment", |ui, host| {
        let w = ui.available_width();
        icons(ui, host, "align", w, &across(st));
    });
    section(ui, host, "Lists", |ui, host| {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            split(ui, host, (Part::Bullets, Action::Bullets), "bullets", ("Bullets", "Bullets"), st.bullets, w);
            split(ui, host, (Part::Numbering, Action::Numbering), "numbering", ("Numbering", "Numbering"), st.numbering, w);
            let list = (Part::Doc(DocPart::Multilevel), Action::Doc(DocAction::Multilevel));
            split(ui, host, list, "multilevel", ("Multilevel", "Multilevel List"), doc.multilevel, w);
            button(ui, host, Action::Doc(DocAction::Sort), Some("sort"), ("Sort", "Sort"), w);
            button(ui, host, Action::Outdent, Some("decrease-indent"), ("Decrease Indent", "Decrease Indent"), w);
            button(ui, host, Action::Indent, Some("increase-indent"), ("Increase Indent", "Increase Indent"), w);
        });
    });
    let length = |ui: &mut Ui, host: &mut dyn Host, which: Length, label: &str| {
        let label = host.tr(label);
        kit::row(ui, &label, |ui, id, w| host.length(ui, which, id, w));
    };
    section(ui, host, "Spacing", |ui, host| {
        let (label, name) = (host.tr("Line spacing"), host.tr("Line Spacing"));
        kit::row(ui, &label, |ui, _, w| {
            if !host.typed(ui, Part::LineSpacing, w) {
                field(ui, host, st, Part::LineSpacing, "Line Spacing", (&st.line_spacing, None), w).on_hover_text(&name);
            }
        });
        length(ui, host, Length::Before, "Before");
        length(ui, host, Length::After, "After");
    });
    section(ui, host, "Indents", |ui, host| {
        length(ui, host, Length::Left, "Left");
        length(ui, host, Length::Right, "Right");
        length(ui, host, Length::First, "First line");
    });
    section(ui, host, "Borders & Shading", |ui, host| {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            menu(ui, host, Part::Doc(DocPart::Shading), "shading", ("Shading", "Shading"), false, w);
            menu(ui, host, Part::Doc(DocPart::Borders), "borders", ("Borders", "Borders"), false, w);
        });
    });
    section(ui, host, "Text Flow", |ui, host| {
        for (i, name) in FLOW.iter().enumerate() {
            let mut on = doc.flow[i];
            if kit::check(ui, &mut on, &host.tr(name)).changed() {
                host.run(Action::Doc(DocAction::Flow(i, on)));
            }
        }
    });
    ui.add_space(8.0);
    let w = ui.available_width();
    button(ui, host, Action::ParagraphDialog, None, ("Paragraph…", "Paragraph…"), w);
}

fn paragraph(ui: &mut Ui, st: &State, host: &mut dyn Host) {
    section(ui, host, "Alignment", |ui, host| {
        let across = across(st);
        let label = host.tr("Horizontal");
        kit::row(ui, &label, |ui, _, w| icons(ui, host, "align", w, &across));
        let up =
            [("align-obj-top", "Top", Anchor::Top), ("align-obj-middle", "Middle", Anchor::Middle), ("align-obj-bottom", "Bottom", Anchor::Bottom)];
        let up = up.map(|(icon, name, a)| (icon, name, st.anchor == Some(a), Action::Anchor(a)));
        let label = host.tr("Vertical");
        kit::row(ui, &label, |ui, _, w| icons(ui, host, "anchor", w, &up));
    });
    section(ui, host, "Lists", |ui, host| {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            split(ui, host, (Part::Bullets, Action::Bullets), "bullets", ("Bullets", "Bullets"), st.bullets, w);
            split(ui, host, (Part::Numbering, Action::Numbering), "numbering", ("Numbering", "Numbering"), st.numbering, w);
            button(ui, host, Action::Outdent, Some("decrease-indent"), ("Decrease Level", "Decrease List Level"), w);
            button(ui, host, Action::Indent, Some("increase-indent"), ("Increase Level", "Increase List Level"), w);
        });
    });
    section(ui, host, "Spacing", |ui, host| {
        row(ui, host, st, Part::LineSpacing, ("Line spacing", "Line Spacing"), (&st.line_spacing, None));
        row(ui, host, st, Part::Columns, ("Columns", "Columns"), (&st.columns, None));
        row(ui, host, st, Part::Direction, ("Direction", "Text Direction"), (&st.direction, None));
    });
    section(ui, host, "More", |ui, host| {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            menu(ui, host, Part::Diagram, "smart-art", ("Diagram", "Convert to Diagram"), false, w);
            button(ui, host, Action::Tabs, Some("ruler"), ("Tabs…", "Tabs…"), w);
        });
    });
    ui.add_space(8.0);
    let w = ui.available_width();
    button(ui, host, Action::ParagraphDialog, None, ("Paragraph…", "Paragraph…"), w);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An app where only what needs no selection works while nothing is selected.
    #[derive(Default)]
    struct App {
        live: bool,
        ran: Vec<Action>,
        opened: Vec<Part>,
    }

    impl Host for App {
        fn tr(&self, english: &str) -> String {
            assert!(NAMES.contains(&english) || DOC_NAMES.contains(&english), "{english} is missing from the names");
            english.to_string()
        }
        fn can(&self, action: Action) -> bool {
            self.live || action == Action::ReplaceFonts
        }
        fn can_open(&self, _: Part) -> bool {
            self.live
        }
        fn run(&mut self, action: Action) {
            self.ran.push(action);
        }
        fn menu(&mut self, part: Part, _: &Response) {
            self.opened.push(part);
        }
    }

    /// The texts the page `tab` shows and where, after `events` one pass each.
    fn draw(app: &mut App, tab: usize, st: &State, events: Vec<Vec<egui::Event>>) -> Vec<(String, egui::Rect)> {
        let ctx = egui::Context::default();
        let mut texts = Vec::new();
        for events in [vec![], vec![]].into_iter().chain(events) {
            app.opened.clear();
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(260.0, 900.0));
            let input = egui::RawInput { events, screen_rect: Some(screen), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| show(ui, &mut { tab }, st, app));
            out.textures_delta.clear();
            texts = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) if !t.galley.text().is_empty() => Some((t.galley.text().to_string(), t.visual_bounding_rect())),
                    _ => None,
                })
                .collect();
        }
        texts
    }

    #[test]
    fn nothing_selected_shows_a_hint_and_dashes() {
        let mut app = App::default();
        let texts = draw(&mut app, 0, &State::default(), vec![]);
        assert!(texts.iter().any(|t| t.0 == "Select text or a text box first"));
        assert_eq!(texts.iter().filter(|t| t.0 == NOTHING).count(), 4, "font, size and two colours: {texts:?}");
        let texts = draw(&mut app, 1, &State::default(), vec![]);
        assert_eq!(texts.iter().filter(|t| t.0 == NOTHING).count(), 3);
        assert!(app.opened.is_empty() && app.ran.is_empty());
    }

    #[test]
    fn every_menu_is_offered_and_every_control_fits() {
        let st = State { live: true, font: "TH Sarabun New".into(), line_spacing: "1.5".into(), ..State::default() };
        let mut app = App { live: true, ..App::default() };
        let texts = draw(&mut app, 0, &st, vec![]);
        assert_eq!(app.opened, [Part::Font, Part::Size, Part::Spacing, Part::Case, Part::FontColor, Part::Highlight]);
        assert!(texts.iter().any(|t| t.0 == "TH Sarabun New") && !texts.iter().any(|t| t.0 == NOTHING));
        assert!(texts.iter().all(|t| t.1.right() <= 260.0), "{texts:?}");
        let texts = draw(&mut app, 1, &st, vec![]);
        assert_eq!(app.opened, [Part::Bullets, Part::Numbering, Part::LineSpacing, Part::Columns, Part::Direction, Part::Diagram]);
        assert!(texts.iter().all(|t| t.1.right() <= 260.0), "{texts:?}");
    }

    #[test]
    fn a_document_has_its_own_controls_and_no_slide_ones() {
        let doc = Doc { flow: [true, false, false, false], ..Doc::default() };
        let st = State { live: true, doc: Some(doc), ..State::default() };
        let mut app = App { live: true, ..App::default() };
        let texts = draw(&mut app, 0, &st, vec![]);
        assert!(app.opened.contains(&Part::Doc(DocPart::Underline)) && app.opened.contains(&Part::Doc(DocPart::Effects)));
        assert!(!texts.iter().any(|t| t.0 == "Replace Fonts…") && texts.iter().all(|t| t.1.right() <= 260.0), "{texts:?}");
        let texts = draw(&mut app, 1, &st, vec![]);
        assert!(!app.opened.contains(&Part::Columns) && !app.opened.contains(&Part::Diagram));
        assert!(texts.iter().any(|t| t.0 == "First line") && texts.iter().all(|t| t.1.right() <= 260.0), "{texts:?}");
        let at = texts.iter().find(|t| t.0 == "Keep with next").map(|t| t.1.center()).unwrap_or_default();
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        draw(&mut app, 1, &st, vec![vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)]]);
        assert_eq!(app.ran, [Action::Doc(DocAction::Flow(1, true))]);
    }

    #[test]
    fn a_list_pill_does_its_action_and_its_chevron_does_not() {
        let st = State { live: true, ..State::default() };
        let mut app = App { live: true, ..App::default() };
        let texts = draw(&mut app, 1, &st, vec![]);
        let label = texts.iter().find(|t| t.0 == "Bullets").map(|t| t.1).unwrap_or(egui::Rect::NOTHING);
        // Two pills across the page: the first one's chevron ends in the middle.
        let chevron = egui::pos2(130.0 - kit::GAP / 2.0 - 12.0, label.center().y);
        for (at, ran) in [(chevron, vec![]), (label.center(), vec![Action::Bullets])] {
            let press =
                |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            draw(&mut app, 1, &st, vec![vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)]]);
            assert_eq!(app.ran, ran);
        }
    }

    #[test]
    fn replace_fonts_works_with_nothing_selected() {
        let mut app = App::default();
        let click = |name: &str, app: &mut App| {
            let at = draw(app, 0, &State::default(), vec![]).into_iter().find(|t| t.0 == name).map(|t| t.1.center()).unwrap_or_default();
            let press =
                |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            draw(app, 0, &State::default(), vec![vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)]]);
        };
        click("Font…", &mut app);
        assert_eq!(app.ran, []);
        click("Replace Fonts…", &mut app);
        assert_eq!(app.ran, [Action::ReplaceFonts]);
    }
}
