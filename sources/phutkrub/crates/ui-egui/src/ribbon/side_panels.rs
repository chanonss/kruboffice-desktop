//! The side panes of the one-line ribbon (owner, 2026-12-06, as KhianKrub's and KhitKrub's): what
//! the Home tab no longer shows on its line, in KhianKrub's design language. Text is open from
//! the start; the panel's title menu switches between them. Every control runs the same command
//! as its ribbon button did.

use super::galleries::smartart_gallery;
use super::home::{font_items, size_items};
use super::{Color32, Icon, SlideApp, Ui, Value, cref_param, enabled, fmt_state, json, run, scheme, widgets};
use deckcraft_model::ColorRef;
use krub_icons::kit;
use krub_icons::text_pane::{self, Action, Align, Anchor, Part};

/// Text: font, character formatting and colour; then the paragraph.
pub const TEXT_PANE: &str = "text";
/// Slides: new, duplicate, layout, sections and size; the background ([`crate::panels::slides_pane`]).
pub const SLIDES_PANE: &str = "slides";

/// Every side pane, in the order of the panel title's menu.
pub const SIDE_PANES: [&str; 2] = [TEXT_PANE, SLIDES_PANE];

/// A side pane's English title, `None` for any other pane.
pub fn pane_title(id: &str) -> Option<&'static str> {
    Some(match id {
        TEXT_PANE => "Text",
        SLIDES_PANE => "Slides",
        _ => return None,
    })
}

/// A side pane's icon, in the panel's title and its menu.
pub fn pane_icon(id: &str) -> Option<Icon> {
    Some(match id {
        TEXT_PANE => Icon::FontColor,
        SLIDES_PANE => Icon::Slide,
        _ => return None,
    })
}

/// Draws side pane `id`'s body.
pub fn show_pane(app: &mut SlideApp, ui: &mut Ui, id: &str) {
    crate::widgets::in_pane(|| match id {
        TEXT_PANE => text_pane(app, ui),
        SLIDES_PANE => crate::panels::slides_pane(app, ui),
        _ => {}
    });
}

/// Open side pane `pane` at page `page` (0 = the first tab), as a click on the panel's title
/// menu and the page's tab would.
pub fn open_side_pane(app: &mut SlideApp, ctx: &egui::Context, pane: &'static str, page: usize) {
    app.ui.pane = Some(pane.into());
    if pane == SLIDES_PANE {
        crate::panels::set_slides_tab(ctx, if page == 0 { crate::panels::SlidesTab::Layout } else { crate::panels::SlidesTab::Background });
        return;
    }
    ctx.data_mut(|d| d.insert_temp(text_page_id(), page));
}

// ---------- Text ----------

/// Where the Text pane keeps which of its pages shows.
pub(crate) fn text_page_id() -> egui::Id {
    egui::Id::unique(("side_pane_page", TEXT_PANE))
}

/// The Text pane: the one the KrubOffice apps share ([`krub_icons::text_pane`]), with this app's
/// commands and menus behind it.
fn text_pane(app: &mut SlideApp, ui: &mut Ui) {
    let st = text_state(app);
    let mut page: usize = ui.data(|d| d.get_temp(text_page_id())).unwrap_or(0);
    text_pane::show(ui, &mut page, &st, &mut Host { app });
    ui.data_mut(|d| d.insert_temp(text_page_id(), page));
}

/// What the selection has, as the pane's fields show it.
fn text_state(app: &mut SlideApp) -> text_pane::State {
    let st = fmt_state(app);
    let sc = scheme(app);
    let thai = crate::i18n::current().is_thai();
    let flag = |k: &str| st.get(k).and_then(Value::as_bool).unwrap_or(false);
    let word = |k: &str| st.get(k).and_then(Value::as_str).unwrap_or("");
    let color = |k: &str| {
        let c: Option<ColorRef> = st.get(k).and_then(|v| serde_json::from_value(v.clone()).ok());
        c.map(|c| crate::theme::to_color32(c.resolve(&sc, None)).to_opaque())
    };
    let named = |c: Option<Color32>, none: &str| c.map_or(crate::i18n::t(none), |c| kit::color_name(c, thai)).to_string();
    let (ink, highlight) = (color("color"), color("highlight"));
    text_pane::State {
        live: enabled(app, "format.bold"),
        font: word("font").to_string(),
        size: st.get("size").and_then(Value::as_f64).map(|s| widgets::fmt_num(s, "")).unwrap_or_default(),
        bold: flag("bold"),
        italic: flag("italic"),
        underline: flag("underline"),
        strike: flag("strike"),
        superscript: flag("superscript"),
        subscript: flag("subscript"),
        color: ink,
        color_name: named(ink, "Automatic"),
        highlight,
        highlight_name: named(highlight, "None"),
        align: match word("align") {
            "l" => Some(Align::Left),
            // No alignment of its own: drawn from the left, when there is a selection at all.
            "" if st.get("align").is_some() => Some(Align::Left),
            "ctr" => Some(Align::Center),
            "r" => Some(Align::Right),
            "just" => Some(Align::Justify),
            "thaiDist" => Some(Align::Thai),
            _ => None,
        },
        anchor: match word("anchor") {
            "t" => Some(Anchor::Top),
            "ctr" => Some(Anchor::Middle),
            "b" => Some(Anchor::Bottom),
            _ => None,
        },
        bullets: flag("bullets"),
        numbering: flag("numbering"),
        line_spacing: line_spacing(st.get("lineSpacing")),
        columns: st.get("columns").and_then(Value::as_u64).map(columns_name).unwrap_or_default(),
        doc: None,
        direction: DIRECTIONS.iter().find(|d| d.2 == word("direction")).map(|d| crate::i18n::t(d.0).to_string()).unwrap_or_default(),
    }
}

/// The directions text can run in: name, what the command takes, what the state says.
const DIRECTIONS: [(&str, &str, &str); 4] = [
    ("Horizontal", "horizontal", "horz"),
    ("Rotate all text 90°", "rotate90", "vert"),
    ("Rotate all text 270°", "rotate270", "vert270"),
    ("Stacked", "stacked", "wordArtVert"),
];

/// Line spacing as the field shows it: lines ("1.5"), or a fixed height in points.
fn line_spacing(v: Option<&Value>) -> String {
    match v.and_then(|v| serde_json::from_value(v.clone()).ok()) {
        Some(deckcraft_model::text::Spacing::Pts(p)) => widgets::fmt_num(p, " pt"),
        Some(deckcraft_model::text::Spacing::Pct(n)) if (n * 10.0 - (n * 10.0).round()).abs() > 0.001 => widgets::fmt_num(n, ""),
        Some(deckcraft_model::text::Spacing::Pct(n)) => format!("{n:.1}"),
        None => "1.0".into(),
    }
}

fn columns_name(n: u64) -> String {
    if n == 1 { crate::i18n::t("1 Column").to_string() } else { crate::i18n::fmt(crate::i18n::t("{n} Columns"), &[("n", &n.to_string())]) }
}

/// The app behind the shared pane.
struct Host<'a> {
    app: &'a mut SlideApp,
}

/// The command an action runs; Tabs… and Replace Fonts… open their dialogs instead, but are there
/// when their command is.
fn command(action: Action) -> (&'static str, Value) {
    let id = match action {
        Action::Grow => "format.grow",
        Action::Shrink => "format.shrink",
        Action::Clear => "format.clear",
        Action::Bold => "format.bold",
        Action::Italic => "format.italic",
        Action::Underline => "format.underline",
        Action::Strike => "format.strikethrough",
        Action::Superscript => "format.superscript",
        Action::Subscript => "format.subscript",
        Action::FontDialog => "format.fontDialog",
        Action::ReplaceFonts => "font.replace",
        Action::Align(Align::Left) => "format.alignLeft",
        Action::Align(Align::Center) => "format.alignCenter",
        Action::Align(Align::Right) => "format.alignRight",
        Action::Align(Align::Justify) => "format.justify",
        Action::Align(Align::Thai) => "format.thaiDistribute",
        Action::Anchor(a) => {
            let to = match a {
                Anchor::Top => "top",
                Anchor::Middle => "middle",
                Anchor::Bottom => "bottom",
            };
            return ("format.anchor", json!({"anchor": to}));
        }
        Action::Outdent => "format.outdent",
        Action::Indent => "format.indent",
        Action::Tabs => "format.tabs",
        Action::Bullets => "format.bullets",
        Action::Numbering => "format.numbering",
        Action::ParagraphDialog => "format.paragraphDialog",
        // The word processor's own: never shown here (`doc: None`).
        Action::Doc(_) => "",
    };
    (id, json!({}))
}

impl text_pane::Host for Host<'_> {
    fn tr(&self, english: &str) -> String {
        crate::i18n::t(english).to_string()
    }

    fn can(&self, action: Action) -> bool {
        enabled(self.app, command(action).0)
    }

    fn can_open(&self, part: Part) -> bool {
        let by = match part {
            // On the web the list opens with nothing selected, so Add Font… is always there.
            Part::Font if self.app.services.store_font.is_some() => return true,
            Part::Font | Part::Size | Part::Spacing | Part::Case | Part::FontColor | Part::Highlight => "format.bold",
            Part::Bullets | Part::LineSpacing | Part::Columns | Part::Direction => "format.bullets",
            Part::Numbering => "format.numbering",
            Part::Diagram => "smartArt.fromText",
            Part::Doc(_) => return false,
        };
        enabled(self.app, by)
    }

    fn run(&mut self, action: Action) {
        match action {
            Action::Tabs => self.app.dialog = Some(crate::dialogs::Dialog::new("tabs")),
            Action::ReplaceFonts => self.app.dialog = Some(crate::dialogs::Dialog::new("replaceFonts")),
            _ => {
                let (id, p) = command(action);
                run(self.app, id, p);
            }
        }
    }

    fn menu(&mut self, part: Part, button: &egui::Response) {
        let app = &mut *self.app;
        if matches!(part, Part::FontColor | Part::Highlight) {
            widgets::color_popup(button).show(|ui| colors(app, ui, part));
            return;
        }
        // Lists close with the pick; menus with galleries or pins stay until a click outside.
        let list = matches!(part, Part::Size | Part::LineSpacing | Part::Columns | Part::Direction);
        let close = if list { egui::PopupCloseBehavior::CloseOnClick } else { egui::PopupCloseBehavior::CloseOnClickOutside };
        let popup = egui::Popup::menu(button).close_behavior(close);
        match part {
            // The gallery brings its own scrolling.
            Part::Diagram => {
                popup.show(|ui| smartart_gallery(app, ui, "smartArt.fromText", json!({}), "", ("", ""), None));
            }
            _ => {
                popup.width(button.rect.width().max(140.0)).show(|ui| {
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| items(app, ui, part));
                });
            }
        }
    }
}

/// The palette of the font colour or the highlight; the ribbon's button then shows what is picked.
pub(super) fn colors(app: &mut SlideApp, ui: &mut Ui, part: Part) {
    let sc = scheme(app);
    let now = deckcraft_engine::cmd::format::text_color(&app.session, part == Part::Highlight);
    let now = now.map(|c| crate::theme::to_color32(c.resolve(&sc, None)).to_opaque());
    if part == Part::FontColor {
        if let Some(Some(c)) = widgets::color_grid(ui, &sc, None, now) {
            app.ui.font_color = c.clone();
            run(app, "format.color", json!({"color": cref_param(&c)}));
        }
    } else if let Some(c) = widgets::color_grid(ui, &sc, Some(crate::i18n::t("No Color")), now) {
        if let Some(c) = &c {
            app.ui.highlight_color = c.clone();
        }
        run(app, "format.highlight", json!({"color": c.map(|c| serde_json::to_value(cref_param(&c)).unwrap_or_default())}));
    }
}

/// A bullet as a list shows it: the interface's fonts have the heavy ✔, not the ✓ that is put in.
pub(crate) fn bullet_shown(ch: &str) -> &str {
    if ch == "✓" { "✔" } else { ch }
}

/// A row of a list; whether it was clicked.
fn item(ui: &mut Ui, name: &str) -> bool {
    kit::list_row(ui, name, None, false).clicked()
}

/// What the list or menu of `part` offers.
fn items(app: &mut SlideApp, ui: &mut Ui, part: Part) {
    match part {
        Part::Font => font_items(app, ui),
        Part::Size => size_items(app, ui),
        Part::Spacing => {
            for (label, pt) in [("Very Tight", -3.0), ("Tight", -1.5), ("Normal", 0.0), ("Loose", 3.0), ("Very Loose", 6.0)] {
                if item(ui, crate::i18n::t(label)) {
                    run(app, "format.spacing", json!({"pt": pt}));
                    ui.close();
                }
            }
        }
        Part::Case => {
            for (label, mode) in [
                ("Sentence case.", "sentence"),
                ("lowercase", "lower"),
                ("UPPERCASE", "upper"),
                ("Capitalize Each Word", "title"),
                ("tOGGLE cASE", "toggle"),
            ] {
                if item(ui, crate::i18n::t(label)) {
                    run(app, "format.case", json!({"mode": mode}));
                    ui.close();
                }
            }
        }
        Part::Bullets => {
            if item(ui, crate::i18n::t("None")) {
                run(app, "format.bullets", json!({"on": false}));
            }
            for ch in ["•", "○", "■", "□", "◆", "➢", "✓", "–", "★"] {
                if item(ui, &crate::i18n::fmt(crate::i18n::t("{ch}  Bullet"), &[("ch", bullet_shown(ch))])) {
                    run(app, "format.bullets", json!({"on": true, "char": ch}));
                }
            }
            ui.separator();
            if item(ui, crate::i18n::t("Bullets and Numbering…")) {
                let mut dlg = crate::dialogs::Dialog::new("bullets");
                dlg.fields.insert("tab".into(), "bulleted".into());
                app.dialog = Some(dlg);
            }
        }
        Part::Numbering => {
            if item(ui, crate::i18n::t("None")) {
                run(app, "format.numbering", json!({"on": false}));
            }
            for (label, sch) in [
                ("1. 2. 3.", "arabicPeriod"),
                ("1) 2) 3)", "arabicParenR"),
                ("I. II. III.", "romanUcPeriod"),
                ("i. ii. iii.", "romanLcPeriod"),
                ("A. B. C.", "alphaUcPeriod"),
                ("a) b) c)", "alphaLcParenR"),
                ("a. b. c.", "alphaLcPeriod"),
            ] {
                if item(ui, label) {
                    run(app, "format.numbering", json!({"on": true, "scheme": sch}));
                }
            }
            ui.separator();
            if item(ui, crate::i18n::t("Bullets and Numbering…")) {
                let mut dlg = crate::dialogs::Dialog::new("bullets");
                dlg.fields.insert("tab".into(), "numbered".into());
                app.dialog = Some(dlg);
            }
        }
        Part::LineSpacing => {
            for v in [1.0, 1.5, 2.0, 2.5, 3.0] {
                if item(ui, &format!("{v:.1}")) {
                    run(app, "format.lineSpacing", json!({"lines": v}));
                }
            }
        }
        Part::Columns => {
            for n in 1..=3 {
                if item(ui, &columns_name(n)) {
                    run(app, "format.columns", json!({"count": n, "spacing": 18}));
                }
            }
            if item(ui, crate::i18n::t("More Columns…")) {
                run(app, "format.columns", json!({}));
            }
        }
        Part::Direction => {
            for (label, dir, _) in DIRECTIONS {
                if item(ui, crate::i18n::t(label)) {
                    run(app, "format.direction", json!({"dir": dir}));
                }
            }
        }
        Part::FontColor | Part::Highlight | Part::Diagram | Part::Doc(_) => {}
    }
}
