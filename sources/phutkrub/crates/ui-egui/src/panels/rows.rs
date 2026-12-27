//! The rows PhutKrub's object panes are made of, drawn with the controls the three KrubOffice
//! apps share ([`krub_icons::kit`]): a name and a number box, a list, a colour or a check box.

use std::ops::RangeInclusive;

use deckcraft_color::ColorScheme;
use deckcraft_model::ColorRef;
use egui::{Color32, Ui};
use krub_icons::kit;
use krub_icons::num_field::NumField;

use crate::{theme, widgets};

/// The number in what was typed, whatever is written around it ("2.54 cm", "45°", "1,5").
pub(super) fn read_number(text: &str) -> Option<f64> {
    let digits = |c: char| match c {
        '0'..='9' | '.' | '-' => Some(c),
        ',' => Some('.'),
        '−' => Some('-'),
        _ => None,
    };
    text.chars().filter_map(digits).collect::<String>().parse().ok().filter(|v: &f64| v.is_finite())
}

/// A number box `width` across, named by `label`; the new value once the person has finished the
/// edit (one undo step).
pub(super) fn number_box(ui: &mut Ui, label: egui::Id, width: f32, value: f64, range: RangeInclusive<f64>, step: f64, suffix: &str) -> Option<f64> {
    let mut v = value;
    let field = NumField::new(&mut v)
        .range(range)
        .clamp_existing_to_range(false)
        .speed(step)
        .max_decimals(2)
        .suffix(suffix)
        .custom_formatter(|v, _| widgets::fmt_num(v, ""))
        .custom_parser(read_number)
        .on_commit()
        .pane(width, [tl!("Increase"), tl!("Decrease")]);
    let changed = ui.add(field).labelled_by(label).changed();
    changed.then_some(v)
}

/// A row with a [`number_box`].
pub(super) fn number(ui: &mut Ui, label: &str, value: f64, range: RangeInclusive<f64>, step: f64, suffix: &str) -> Option<f64> {
    ui.push_id(label, |ui| kit::row(ui, tl!(label), |ui, id, w| number_box(ui, id, w, value, range, step, suffix))).inner
}

/// A row with a list of `(name, value)`; the value picked, when it is another one.
pub(super) fn choice<'v>(ui: &mut Ui, label: &str, current: &str, items: &[(&str, &'v str)]) -> Option<&'v str> {
    let looks: Vec<(&str, &'v str, Option<krub_icons::line_style::Look>)> = items.iter().map(|(l, v)| (*l, *v, None)).collect();
    line_choice(ui, label, current, &looks)
}

/// [`choice`] with a line drawn for each item that has one.
pub(super) fn line_choice<'v>(
    ui: &mut Ui,
    label: &str,
    current: &str,
    items: &[(&str, &'v str, Option<krub_icons::line_style::Look>)],
) -> Option<&'v str> {
    let list: Vec<kit::Choice<&'v str>> = items.iter().map(|(l, v, line)| kit::Choice { value: *v, name: tl!(l), line: *line }).collect();
    let now = items.iter().map(|(_, v, _)| *v).find(|v| *v == current);
    let label = tl!(label);
    let picked = kit::row(ui, label, |ui, id, w| {
        let (resp, picked) = kit::choose(ui, label, w, now, current, &list);
        let _ = resp.labelled_by(id);
        picked
    });
    picked.filter(|v| *v != current)
}

/// A check box; the new state when it was clicked.
pub(super) fn check(ui: &mut Ui, label: &str, on: bool) -> Option<bool> {
    let mut v = on;
    kit::check(ui, &mut v, tl!(label)).changed().then_some(v)
}

/// `color` as the presentation's theme shows it.
pub(super) fn shown(color: &ColorRef, scheme: &ColorScheme) -> Color32 {
    theme::to_color32(color.resolve(scheme, None))
}

/// A colour field called `name`, showing `current` (`None`: no colour, or one the pane can't
/// show), that opens the colour menu with `none` as its "no colour" entry. `Some(None)` is that
/// entry.
pub(super) fn color_field(
    ui: &mut Ui,
    name: &str,
    current: Option<Color32>,
    scheme: &ColorScheme,
    none: Option<&str>,
) -> (egui::Response, Option<Option<ColorRef>>) {
    let text = current.map_or(tl!("None"), |c| kit::color_name(c.to_opaque(), crate::i18n::current().is_thai()));
    let r = kit::Field::new(tl!(name), text).swatch(current.map(Color32::to_opaque)).show(ui);
    let mut picked = None;
    widgets::color_popup(&r).show(|ui| {
        if let Some(c) = widgets::color_grid(ui, scheme, none.map(|l| tl!(l)), current) {
            picked = Some(c);
        }
    });
    (r, picked)
}

/// A row with a [`color_field`].
pub(super) fn color(
    ui: &mut Ui,
    label: &str,
    name: &str,
    current: Option<Color32>,
    scheme: &ColorScheme,
    none: Option<&str>,
) -> Option<Option<ColorRef>> {
    kit::row(ui, tl!(label), |ui, _, _| color_field(ui, name, current, scheme, none).1)
}

/// A pill that opens a menu; the menu stays open until something outside it is clicked or an item
/// closes it.
pub(super) fn menu(ui: &mut Ui, icon: &str, label: &str, width: f32, enabled: bool, add: impl FnOnce(&mut Ui)) -> egui::Response {
    let r = ui.add_enabled(enabled, |ui: &mut Ui| kit::Pill::new(tl!(label)).icon(icon).menu().width(width).show(ui));
    if enabled {
        egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(add);
    }
    r
}

/// A pill that runs engine command `id`, greyed while the command is not available.
pub(super) fn command(app: &mut crate::SlideApp, ui: &mut Ui, icon: &str, label: &str, width: f32, id: &str, p: serde_json::Value) {
    let enabled = crate::ribbon::enabled(app, id);
    if ui.add_enabled(enabled, |ui: &mut Ui| kit::Pill::new(tl!(label)).icon(icon).width(width).show(ui)).clicked() {
        super::run(app, id, p);
    }
}

/// A folding section of an object pane, its folding kept under `key`; `open` at first.
pub(super) fn section(ui: &mut Ui, key: &str, title: &str, open: bool, add: impl FnOnce(&mut Ui)) {
    krub_icons::pane_ui::section(ui, krub_icons::pane_ui::id(("phut_object_section", key)), tl!(title), open, add);
}
