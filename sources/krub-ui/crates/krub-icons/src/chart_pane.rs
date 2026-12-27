//! The chart pane, the same in every KrubOffice app (owner, 2026-11-19, from the approved draft
//! after Word's Format Chart Area pane): a list of the chart's parts at the top (Chart Area,
//! Plot Area, Chart Title, Legend, the axes, the gridlines, each series), then four sub-panels
//! in a segmented control:
//!
//! - **Chart**: the app's own sections, [`Host::chart`], with the chart types as [`types`] draws
//!   them (six picture tiles, a menu of the others and one of the type's arrangements);
//! - **Fill and Line**: Fill (No fill, Solid, Automatic; colour, transparency) and Border (No
//!   line, Solid, Automatic; colour, transparency, width, compound and dash drawn as lines) and,
//!   for the chart area, Rounded corners;
//! - **Effects**: Shadow, Glow and Soft Edges;
//! - **Text**: Text Fill, Text Outline and the font size, for the parts that show text.
//!
//! The format itself is `krub_chart_format`; this returns the edits the person made, which the
//! app runs as its own command. 3-D Format and 3-D Rotation are left out: no app draws charts in
//! 3-D. The apps run different egui versions, so this uses only what they share.

use egui::Ui;
use krub_chart_format::{Color, Compound, Dash, Edit, Fill, Format, Formats, Kind, Part};

use crate::kit::{self, Choice, Pic};
use crate::line_style::Look;
use crate::shape_pane::Number;

/// What each app draws its own way.
pub trait Host {
    /// A colour field called `name` showing `current`, as wide as there is room for;
    /// `Some(colour)` when one is picked. `key` is unique to the field ("fill", "border",
    /// "shadow", "glow", "text", "outline").
    fn color(&mut self, ui: &mut Ui, key: &'static str, name: &str, current: Option<Color>, enabled: bool) -> Option<Color>;
    /// A number box; `Some(v)` when the person changed it.
    fn number(&mut self, ui: &mut Ui, n: Number) -> Option<f32> {
        crate::shape_pane::number_field(ui, n)
    }
    /// The Chart sub-panel: the app's own sections.
    fn chart(&mut self, ui: &mut Ui);
}

/// The English names the pane shows (for the apps' translation tables and tests).
pub const NAMES: [&str; 62] = [
    "Chart",
    "Fill and Line",
    "Effects",
    "Text",
    "Format:",
    "Fill",
    "Border",
    "No fill",
    "No line",
    "Solid",
    "Automatic",
    "Color:",
    "Transparency:",
    "Width:",
    "Compound type:",
    "Dash type:",
    "Rounded corners",
    "Shadow",
    "Glow",
    "Soft Edges",
    "Blur:",
    "Angle:",
    "Distance:",
    "Size:",
    "Text Fill",
    "Text Outline",
    "Font",
    "Font size:",
    "Reset to Automatic",
    "Chart Area",
    "Plot Area",
    "Chart Title",
    "Legend",
    "Horizontal Axis",
    "Vertical Axis",
    "Gridlines",
    "Single",
    "Double",
    "Thick Thin",
    "Thin Thick",
    "Triple",
    "Dotted",
    "Dashed",
    "Long dash",
    "Solid fill",
    "Fill color",
    "Line color",
    "Shadow color",
    "Glow color",
    "Text color",
    "Outline color",
    "Chart type",
    "Columns",
    "Bars",
    "Line",
    "Area",
    "Pie",
    "Doughnut",
    "Other types",
    "Arrangement:",
    "Gridlines have no effects.",
    "This part shows no text.",
];

/// The six types with a tile of their own, as `(icon, name)`.
pub const MAIN_TYPES: [(&str, &str); 6] =
    [("column", "Columns"), ("bar", "Bars"), ("line", "Line"), ("area", "Area"), ("pie", "Pie"), ("doughnut", "Doughnut")];

/// The chart types an app has and the one the chart is.
#[derive(Clone, Copy)]
pub struct Types<'a> {
    /// The chart's place in [`MAIN_TYPES`], when it is one of them in any arrangement.
    pub main: Option<usize>,
    /// Every other type, as `(icon, translated name)`; an empty name is a line between groups.
    pub others: &'a [(&'a str, String)],
    pub other: Option<usize>,
    /// The arrangements of the chart's type (clustered, stacked, 100 %), as `(icon, translated
    /// name)`; fewer than two hides the menu.
    pub arrangements: &'a [(&'a str, String)],
    pub arrangement: Option<usize>,
}

/// What was picked in [`types`], by its place in the list it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypePick {
    Main(usize),
    Other(usize),
    Arrangement(usize),
}

/// The Chart type section: the six tiles, the menu of other types and the one of arrangements.
pub fn types(ui: &mut Ui, t: &Types, tr: &dyn Fn(&str) -> String) -> Option<TypePick> {
    let mut picked = None;
    section(ui, "type", tr("Chart type"), |ui| {
        let w = kit::col_w(ui, 3);
        kit::grid(ui, |ui| {
            for (i, (icon, name)) in MAIN_TYPES.iter().enumerate() {
                let pic = |ui: &Ui, r: egui::Rect, ink: egui::Color32| {
                    crate::chart_icons::paint(ui.painter(), r, icon, ink);
                };
                if kit::Tile::new(&tr(name), Pic::Draw(&pic)).on(t.main == Some(i)).width(w).show(ui).clicked() && t.main != Some(i) {
                    picked = Some(TypePick::Main(i));
                }
            }
        });
        if !t.others.is_empty() {
            let title = tr("Other types");
            let now = t.other.and_then(|i| t.others.get(i));
            let label = now.map_or(title.as_str(), |(_, n)| n.as_str());
            let pic = |ui: &Ui, r: egui::Rect, ink: egui::Color32| {
                crate::chart_icons::paint(ui.painter(), r, now.map_or("scatter", |(i, _)| i), ink);
            };
            let name = if now.is_some() { format!("{title}: {label}") } else { title.clone() };
            let r = kit::Pill::new(label).name(&name).pic(Pic::Draw(&pic)).on(now.is_some()).menu().show(ui);
            if let Some(i) = type_menu(ui, &r, t.others, t.other) {
                picked = Some(TypePick::Other(i));
            }
        }
        if t.arrangements.len() > 1 {
            let label = tr("Arrangement:");
            let label = label.trim_end_matches(':');
            let now = t.arrangement.and_then(|i| t.arrangements.get(i)).map_or("", |(_, n)| n.as_str());
            kit::row(ui, label, |ui, id, w| {
                let r = kit::Field::new(label, now).width(w).show(ui).labelled_by(id);
                if let Some(i) = type_menu(ui, &r, t.arrangements, t.arrangement) {
                    picked = Some(TypePick::Arrangement(i));
                }
            });
        }
    });
    picked
}

/// The menu `at` opens: `items` with their icons; the one picked, when it is another one.
fn type_menu(ui: &Ui, at: &egui::Response, items: &[(&str, String)], current: Option<usize>) -> Option<usize> {
    let mut picked = None;
    if !ui.is_enabled() {
        return None;
    }
    egui::Popup::menu(at).show(|ui| {
        ui.set_min_width(200.0);
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            for (i, (icon, name)) in items.iter().enumerate() {
                if name.is_empty() {
                    ui.separator();
                    continue;
                }
                let pic = |ui: &Ui, r: egui::Rect, ink: egui::Color32| {
                    crate::chart_icons::paint(ui.painter(), r, icon, ink);
                };
                if kit::menu_item(ui, Pic::Draw(&pic), name, current == Some(i)).clicked() {
                    picked = Some(i).filter(|i| current != Some(*i));
                    ui.close();
                }
            }
        });
    });
    picked
}

/// The sub-panels, in the segmented control's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Chart,
    FillLine,
    Effects,
    Text,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Chart, Tab::FillLine, Tab::Effects, Tab::Text];

    fn icon(self) -> &'static str {
        match self {
            Tab::Chart => "chart",
            Tab::FillLine => "shape-fill",
            Tab::Effects => "effects",
            Tab::Text => "fontcolor",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tab::Chart => "Chart",
            Tab::FillLine => "Fill and Line",
            Tab::Effects => "Effects",
            Tab::Text => "Text",
        }
    }
}

fn tab_id() -> egui::Id {
    crate::pane_ui::id("krub_chart_tab")
}

fn part_id() -> egui::Id {
    crate::pane_ui::id("krub_chart_part")
}

/// The sub-panel shown now.
pub fn current_tab(ctx: &egui::Context) -> Tab {
    let i = ctx.data_mut(|d| *d.get_persisted_mut_or(tab_id(), 0usize));
    Tab::ALL.get(i).copied().unwrap_or(Tab::Chart)
}

/// Shows sub-panel `tab` next time (as a click on its slot does).
pub fn set_tab(ctx: &egui::Context, tab: Tab) {
    let i = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0);
    ctx.data_mut(|d| d.insert_persisted(tab_id(), i));
}

/// The part chosen in the list, among `parts`.
pub fn current_part(ctx: &egui::Context, parts: &[(Part, String)]) -> Part {
    let chosen = ctx.data_mut(|d| d.get_persisted::<String>(part_id())).and_then(|s| krub_chart_format::part_from_id(&s));
    match chosen {
        Some(p) if parts.iter().any(|(q, _)| *q == p) => p,
        _ => parts.first().map_or(Part::ChartArea, |(p, _)| *p),
    }
}

/// Chooses `part` in the list (as picking it does).
pub fn set_part(ctx: &egui::Context, part: Part) {
    ctx.data_mut(|d| d.insert_persisted(part_id(), krub_chart_format::part_id(part)));
}

/// A folding section of the pane, for the app's own ones too; `title` is translated.
pub fn section(ui: &mut Ui, key: &str, title: String, add: impl FnOnce(&mut Ui)) {
    crate::pane_ui::section(ui, crate::pane_ui::id(("krub_chart_section", key)), &title, true, add);
}

/// A row of choices (No fill, Solid, Automatic) as a unified segmented pill strip.
fn kinds(ui: &mut Ui, current: Kind, none: &str, solid: &str, tr: &dyn Fn(&str) -> String) -> Option<Kind> {
    const KINDS: [Kind; 3] = [Kind::None, Kind::Solid, Kind::Auto];
    let names = [tr(none), tr(solid), tr("Automatic")];
    let slots: Vec<crate::kit::Slot> = KINDS.iter().zip(&names).map(|(k, n)| crate::kit::Slot::text(n, current == *k)).collect();
    let id = crate::compat::scope_id(ui).with(("chart_kind", none));
    let w = ui.available_width();
    crate::kit::strip(ui, id, w, &slots).and_then(|i| KINDS.get(i).copied()).filter(|k| *k != current)
}

/// The segmented control, the list of parts and the chosen sub-panel. `parts` are the chart's
/// parts with their (translated) names, the chart area first. `locked` greys the format of a
/// locked chart; the app greys its own sections. Returns this frame's edits.
pub fn show(
    ui: &mut Ui,
    parts: &[(Part, String)],
    formats: &Formats,
    locked: bool,
    tr: &dyn Fn(&str) -> String,
    host: &mut dyn Host,
) -> Vec<(Part, Edit)> {
    let mut edits = Vec::new();
    let segments: Vec<crate::pane_ui::Segment> = Tab::ALL.iter().map(|t| crate::pane_ui::Segment { icon: t.icon(), label: tr(t.name()) }).collect();
    let tab = Tab::ALL.get(crate::pane_ui::segmented(ui, tab_id(), &segments, 0)).copied().unwrap_or(Tab::Chart);
    if tab == Tab::Chart {
        host.chart(ui);
        return edits;
    }
    let part = current_part(ui.ctx(), parts);
    let label = tr("Format:");
    let label = label.trim_end_matches(':');
    kit::row(ui, label, |ui, id, w| {
        let items: Vec<Choice<Part>> = parts.iter().map(|(p, n)| Choice::new(*p, n.as_str())).collect();
        let (resp, picked) = kit::choose(ui, label, w, Some(part), "", &items);
        let _ = resp.labelled_by(id);
        if let Some(p) = picked {
            set_part(ui.ctx(), p);
        }
    });
    let part = current_part(ui.ctx(), parts);
    let f = formats.get(part);
    ui.add_enabled_ui(!locked, |ui| {
        let mut out = |e: Edit| edits.push((part, e));
        sub_panel(ui, tab, part, &f, formats.rounded_corners, tr, host, &mut out);
        if !f.is_auto() {
            ui.add_space(4.0);
            // Across the pane, like the other panes' last actions (owner, 2026-11-22).
            if kit::Pill::new(&tr("Reset to Automatic")).centred().show(ui).clicked() {
                out(Edit::Reset);
            }
        }
    });
    edits
}

/// The sections of `tab` for `part`.
#[allow(clippy::too_many_arguments)]
fn sub_panel(
    ui: &mut Ui,
    tab: Tab,
    part: Part,
    f: &Format,
    rounded: bool,
    tr: &dyn Fn(&str) -> String,
    host: &mut dyn Host,
    out: &mut dyn FnMut(Edit),
) {
    match tab {
        Tab::Chart => {}
        Tab::FillLine => {
            if part.has_fill() {
                section(ui, "fill", tr("Fill"), |ui| fill(ui, f, tr, host, out));
            }
            let title = if part.has_fill() { tr("Border") } else { tr("Line") };
            section(ui, "border", title, |ui| {
                border(ui, f, tr, host, out);
                if part == Part::ChartArea
                    && let Some(on) = check(ui, tr, "Rounded corners", rounded)
                {
                    out(Edit::RoundedCorners(on));
                }
            });
        }
        Tab::Effects => {
            if part.has_effects() {
                section(ui, "shadow", tr("Shadow"), |ui| shadow(ui, f, tr, host, out));
                section(ui, "glow", tr("Glow"), |ui| glow(ui, f, tr, host, out));
                section(ui, "soft", tr("Soft Edges"), |ui| soft(ui, f, tr, host, out));
            } else {
                kit::caption(ui, &tr("Gridlines have no effects."));
            }
        }
        Tab::Text => {
            if part.has_text() {
                section(ui, "text_fill", tr("Text Fill"), |ui| text_fill(ui, f, tr, host, out));
                section(ui, "outline", tr("Text Outline"), |ui| outline(ui, f, tr, host, out));
                section(ui, "font", tr("Font"), |ui| font(ui, f, tr, host, out));
            } else {
                kit::caption(ui, &tr("This part shows no text."));
            }
        }
    }
}

/// A check box called `label` (English); its new state when it was clicked.
fn check(ui: &mut Ui, tr: &dyn Fn(&str) -> String, label: &str, on: bool) -> Option<bool> {
    let mut v = on;
    kit::check(ui, &mut v, &tr(label)).changed().then_some(v)
}

/// A number row: label, then the app's box. `Some(v)` when changed.
#[allow(clippy::too_many_arguments)]
fn number(
    ui: &mut Ui,
    host: &mut dyn Host,
    tr: &dyn Fn(&str) -> String,
    key: &'static str,
    label: &str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
    enabled: bool,
) -> Option<f32> {
    let text = tr(label);
    let name = text.trim_end_matches(':');
    let speed = if suffix == "%" || suffix == "°" { 1.0 } else { 0.25 };
    let steps = [tr("Increase"), tr("Decrease")];
    let steps = [steps[0].as_str(), steps[1].as_str()];
    kit::row(ui, name, |ui, label, width| host.number(ui, Number { key, label, name, value, range, speed, suffix, enabled, width, steps }))
}

fn color_row(
    ui: &mut Ui,
    host: &mut dyn Host,
    tr: &dyn Fn(&str) -> String,
    key: &'static str,
    current: Option<Color>,
    enabled: bool,
) -> Option<Color> {
    let label = tr("Color:");
    let name = tr(match key {
        "fill" => "Fill color",
        "border" => "Line color",
        "shadow" => "Shadow color",
        "glow" => "Glow color",
        "text" => "Text color",
        _ => "Outline color",
    });
    kit::row(ui, label.trim_end_matches(':'), |ui, _, _| host.color(ui, key, &name, current, enabled))
}

/// A row with a list of lines; the one picked.
fn lines<T: PartialEq + Copy>(ui: &mut Ui, tr: &dyn Fn(&str) -> String, label: &str, now: Option<T>, items: &[(T, Look, &str)]) -> Option<T> {
    let label = tr(label);
    let label = label.trim_end_matches(':');
    let names: Vec<String> = items.iter().map(|i| tr(i.2)).collect();
    let list: Vec<Choice<T>> = items.iter().zip(&names).map(|((v, look, _), n)| Choice { value: *v, name: n, line: Some(*look) }).collect();
    kit::row(ui, label, |ui, id, w| {
        let (resp, picked) = kit::choose(ui, label, w, now, "", &list);
        let _ = resp.labelled_by(id);
        picked
    })
}

fn fill(ui: &mut Ui, f: &Format, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, out: &mut dyn FnMut(Edit)) {
    if let Some(k) = kinds(ui, f.fill.kind(), "No fill", "Solid fill", tr) {
        out(Edit::Fill(k));
    }
    let solid = f.fill.solid();
    if let Some(c) = color_row(ui, host, tr, "fill", solid.map(|(c, _)| c), true) {
        out(Edit::FillColor(c));
    }
    let t = match f.fill {
        Fill::Solid { transparency, .. } => transparency,
        _ => 0.0,
    };
    if let Some(v) = number(ui, host, tr, "fill_transparency", "Transparency:", t, 0.0..=100.0, "%", solid.is_some()) {
        out(Edit::FillTransparency(v));
    }
}

fn compound_look(c: Compound) -> Look {
    match c {
        Compound::Single => Look::Solid,
        Compound::Double => Look::Double,
        Compound::ThickThin => Look::ThickThin,
        Compound::ThinThick => Look::ThinThick,
        Compound::Triple => Look::ThickBetweenThin,
    }
}

fn dash_look(d: Dash) -> Look {
    match d {
        Dash::Solid => Look::Solid,
        Dash::Dotted => Look::Dotted,
        Dash::Dashed => Look::Dashed,
        Dash::LongDash => Look::LongDash,
        Dash::DashDot => Look::DashDot,
    }
}

fn border(ui: &mut Ui, f: &Format, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, out: &mut dyn FnMut(Edit)) {
    if let Some(k) = kinds(ui, f.border.kind(), "No line", "Solid", tr) {
        out(Edit::Border(k));
    }
    let line = f.border.line().copied();
    let on = line.is_some();
    let l = line.unwrap_or_default();
    if let Some(c) = color_row(ui, host, tr, "border", line.map(|l| l.color), true) {
        out(Edit::BorderColor(c));
    }
    if let Some(v) = number(ui, host, tr, "border_transparency", "Transparency:", l.transparency, 0.0..=100.0, "%", on) {
        out(Edit::BorderTransparency(v));
    }
    if let Some(v) = number(ui, host, tr, "border_width", "Width:", l.width, 0.0..=20.0, " pt", true) {
        out(Edit::BorderWidth(v));
    }
    let compounds = Compound::ALL.map(|c| (c, compound_look(c), c.name()));
    if let Some(c) = lines(ui, tr, "Compound type:", on.then_some(l.compound), &compounds) {
        out(Edit::Compound(c));
    }
    let dashes = Dash::ALL.map(|d| (d, dash_look(d), d.name()));
    if let Some(d) = lines(ui, tr, "Dash type:", on.then_some(l.dash), &dashes) {
        out(Edit::Dash(d));
    }
}

fn shadow(ui: &mut Ui, f: &Format, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, out: &mut dyn FnMut(Edit)) {
    let on = f.shadow.is_some();
    if let Some(on) = check(ui, tr, "Shadow", on) {
        out(Edit::Shadow(on));
    }
    let s = f.shadow.unwrap_or_default();
    if let Some(c) = color_row(ui, host, tr, "shadow", Some(s.color), on) {
        out(Edit::ShadowColor(c));
    }
    if let Some(v) = number(ui, host, tr, "shadow_transparency", "Transparency:", s.transparency, 0.0..=100.0, "%", on) {
        out(Edit::ShadowTransparency(v));
    }
    if let Some(v) = number(ui, host, tr, "shadow_blur", "Blur:", s.blur, 0.0..=100.0, " pt", on) {
        out(Edit::ShadowBlur(v));
    }
    if let Some(v) = number(ui, host, tr, "shadow_angle", "Angle:", s.angle, 0.0..=359.0, "°", on) {
        out(Edit::ShadowAngle(v));
    }
    if let Some(v) = number(ui, host, tr, "shadow_distance", "Distance:", s.distance, 0.0..=200.0, " pt", on) {
        out(Edit::ShadowDistance(v));
    }
}

fn glow(ui: &mut Ui, f: &Format, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, out: &mut dyn FnMut(Edit)) {
    let on = f.glow.is_some();
    let g = f.glow.unwrap_or_default();
    if let Some(v) = number(ui, host, tr, "glow_size", "Size:", if on { g.size } else { 0.0 }, 0.0..=150.0, " pt", true) {
        out(Edit::GlowSize(v));
    }
    if let Some(c) = color_row(ui, host, tr, "glow", Some(g.color), on) {
        out(Edit::GlowColor(c));
    }
    if let Some(v) = number(ui, host, tr, "glow_transparency", "Transparency:", g.transparency, 0.0..=100.0, "%", on) {
        out(Edit::GlowTransparency(v));
    }
}

fn soft(ui: &mut Ui, f: &Format, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, out: &mut dyn FnMut(Edit)) {
    if let Some(v) = number(ui, host, tr, "soft_edge", "Size:", f.soft_edge, 0.0..=100.0, " pt", true) {
        out(Edit::SoftEdge(v));
    }
}

fn text_fill(ui: &mut Ui, f: &Format, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, out: &mut dyn FnMut(Edit)) {
    if let Some(k) = kinds(ui, f.text.fill.kind(), "No fill", "Solid fill", tr) {
        out(Edit::TextFill(k));
    }
    let solid = f.text.fill.solid();
    if let Some(c) = color_row(ui, host, tr, "text", solid.map(|(c, _)| c), true) {
        out(Edit::TextColor(c));
    }
    let t = match f.text.fill {
        Fill::Solid { transparency, .. } => transparency,
        _ => 0.0,
    };
    if let Some(v) = number(ui, host, tr, "text_transparency", "Transparency:", t, 0.0..=100.0, "%", solid.is_some()) {
        out(Edit::TextTransparency(v));
    }
}

fn outline(ui: &mut Ui, f: &Format, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, out: &mut dyn FnMut(Edit)) {
    let current = if f.text.outline.is_some() { Kind::Solid } else { Kind::None };
    let names = [tr("No line"), tr("Solid")];
    let slots = [kit::Slot::text(&names[0], current == Kind::None), kit::Slot::text(&names[1], current == Kind::Solid)];
    let w = ui.available_width();
    match kit::strip(ui, crate::pane_ui::id("krub_chart_outline_kind"), w, &slots) {
        Some(0) if current != Kind::None => out(Edit::TextOutline(false)),
        Some(1) if current != Kind::Solid => out(Edit::TextOutline(true)),
        _ => {}
    }
    let o = f.text.outline.unwrap_or_default();
    let on = f.text.outline.is_some();
    if let Some(c) = color_row(ui, host, tr, "outline", Some(o.color), true) {
        out(Edit::TextOutlineColor(c));
    }
    if let Some(v) = number(ui, host, tr, "outline_width", "Width:", o.width, 0.0..=20.0, " pt", on) {
        out(Edit::TextOutlineWidth(v));
    }
}

fn font(ui: &mut Ui, f: &Format, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, out: &mut dyn FnMut(Edit)) {
    let auto = f.text.size.is_none();
    if let Some(v) = number(ui, host, tr, "font_size", "Font size:", f.text.size.unwrap_or(10.0), 1.0..=400.0, " pt", true) {
        out(Edit::FontSize(Some(v)));
    }
    if let Some(auto) = check(ui, tr, "Automatic", auto) {
        out(Edit::FontSize(if auto { None } else { Some(f.text.size.unwrap_or(10.0)) }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;
    impl Host for Fake {
        fn color(&mut self, ui: &mut Ui, _: &'static str, _: &str, _: Option<Color>, _: bool) -> Option<Color> {
            ui.label("colour");
            None
        }
        fn chart(&mut self, ui: &mut Ui) {
            ui.label("the app's own sections");
        }
    }

    #[test]
    fn every_sub_panel_draws_for_every_part() {
        let ctx = egui::Context::default();
        let parts: Vec<(Part, String)> =
            [Part::ChartArea, Part::PlotArea, Part::Title, Part::Gridlines, Part::Series(0)].iter().map(|p| (*p, p.name().to_string())).collect();
        let mut fs = Formats::default();
        fs.apply(Part::ChartArea, &Edit::Shadow(true));
        for tab in Tab::ALL {
            for (p, _) in &parts {
                set_tab(&ctx, tab);
                set_part(&ctx, *p);
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let edits = show(ui, &parts, &fs, false, &|s| s.to_string(), &mut Fake);
                    assert!(edits.is_empty(), "nothing clicked");
                });
                out.textures_delta.clear();
                assert_eq!(current_tab(&ctx), tab);
            }
        }
        assert_eq!(current_part(&ctx, &parts[..2]), Part::ChartArea, "a part the chart lacks falls back to the first");
    }

    #[test]
    fn the_current_type_is_marked_and_a_click_picks_another() {
        use egui::{Event, PointerButton, pos2};
        let ctx = egui::Context::default();
        let others = [("scatter", "Scatter".to_string())];
        let kinds = [("column", "Clustered".to_string()), ("columnStacked", "Stacked".to_string())];
        let t = Types { main: Some(0), others: &others, other: None, arrangements: &kinds, arrangement: Some(0) };
        let mut picked = None;
        // The second tile of the first row (Bar), then the first (Column, the current one).
        for (x, want) in [(150.0, Some(TypePick::Main(1))), (30.0, None)] {
            picked = None;
            let at = pos2(x, 70.0);
            for events in [
                vec![Event::PointerMoved(at)],
                vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Default::default() }],
                vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Default::default() }],
            ] {
                let input = egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(260.0, 600.0))),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| picked = types(ui, &t, &|s| s.to_string()).or(picked));
                out.textures_delta.clear();
            }
            assert_eq!(picked, want, "at {x}");
        }
        let _ = picked;
        for n in MAIN_TYPES {
            assert!(NAMES.contains(&n.1) && crate::chart_icons::IDS.contains(&n.0));
        }
    }
}
