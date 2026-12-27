//! A number field you type into.
//!
//! egui's `DragValue` also changes its value when it is dragged sideways and shows a resize cursor
//! over it. This field is an ordinary text box for a number: the pointer over it is the usual text
//! cursor, a click selects the number, and typing replaces it. It takes the same settings as
//! `DragValue` (range, decimals, a unit suffix, a custom formatter and parser) so it replaces it
//! one for one; the up and down arrow keys still step the value by `speed` while it has the focus.
//! With `pane`, it is a side pane's number box ([`crate::kit::number_shell`]): a rounded field of a
//! given width with the arrows inside its right edge.
//!
//! KhianKrub's field, shared since 2026-12-22.

use std::ops::RangeInclusive;

use egui::emath::Numeric;
use egui::{FontId, Id, Key, Modifiers, Response, TextEdit, TextStyle, Ui, Widget};

type Formatter<'a> = Box<dyn Fn(f64, RangeInclusive<usize>) -> String + 'a>;
type Parser<'a> = Box<dyn Fn(&str) -> Option<f64> + 'a>;

/// The text being edited, kept between frames while the field has the focus.
#[derive(Clone, Default)]
struct Editing {
    text: String,
    /// The value the text belongs to: when something else changes the value, the text is stale.
    value: f64,
    /// The value when editing began, which Escape goes back to.
    start: f64,
}

pub struct NumField<'a> {
    get_set: Box<dyn FnMut(Option<f64>) -> f64 + 'a>,
    speed: f64,
    range: RangeInclusive<f64>,
    clamp_existing: bool,
    min_decimals: usize,
    max_decimals: Option<usize>,
    suffix: String,
    formatter: Option<Formatter<'a>>,
    parser: Option<Parser<'a>>,
    /// A side pane's box this wide.
    pane: Option<f32>,
    /// The names of the arrow buttons.
    step_names: [&'a str; 2],
    /// Whether the value changes only when the edit is finished.
    on_commit: bool,
}

impl<'a> NumField<'a> {
    pub fn new<N: Numeric>(value: &'a mut N) -> Self {
        let mut field = Self {
            get_set: Box::new(move |v: Option<f64>| {
                if let Some(v) = v {
                    *value = N::from_f64(v);
                }
                value.to_f64()
            }),
            speed: 1.0,
            range: f64::NEG_INFINITY..=f64::INFINITY,
            clamp_existing: true,
            min_decimals: 0,
            max_decimals: None,
            suffix: String::new(),
            formatter: None,
            parser: None,
            pane: None,
            step_names: ["Increase", "Decrease"],
            on_commit: false,
        };
        if N::INTEGRAL {
            field.max_decimals = Some(0);
            field.range = N::MIN.to_f64()..=N::MAX.to_f64();
            field.speed = 0.25;
        }
        field
    }

    /// How much the arrow keys change the value (and so how many decimals it shows).
    pub fn speed(mut self, speed: impl Into<f64>) -> Self {
        self.speed = speed.into();
        self
    }

    /// A side pane's number box, `width` across, with ▲▼ inside its right edge that step the value
    /// by `speed`; `names` are what the arrows are called.
    pub fn pane(mut self, width: f32, names: [&'a str; 2]) -> Self {
        self.pane = Some(width);
        self.step_names = names;
        self
    }

    /// Changes the value once, when the person leaves the box or presses Enter, instead of with
    /// every key: for an app that runs a command (an undo step) for each change.
    pub fn on_commit(mut self) -> Self {
        self.on_commit = true;
        self
    }

    pub fn range<N: Numeric>(mut self, range: RangeInclusive<N>) -> Self {
        self.range = range.start().to_f64()..=range.end().to_f64();
        self
    }

    /// Whether a value outside the range is pulled into it when the field is drawn (default), or kept
    /// until the user edits it.
    pub fn clamp_existing_to_range(mut self, clamp: bool) -> Self {
        self.clamp_existing = clamp;
        self
    }

    pub fn min_decimals(mut self, decimals: usize) -> Self {
        self.min_decimals = decimals;
        self
    }

    pub fn max_decimals(mut self, decimals: usize) -> Self {
        self.max_decimals = Some(decimals);
        self
    }

    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }

    pub fn custom_formatter(mut self, formatter: impl 'a + Fn(f64, RangeInclusive<usize>) -> String) -> Self {
        self.formatter = Some(Box::new(formatter));
        self
    }

    pub fn custom_parser(mut self, parser: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        self.parser = Some(Box::new(parser));
        self
    }
}

fn clamp_to(value: f64, range: &RangeInclusive<f64>) -> f64 {
    if value.is_nan() { value } else { value.clamp(*range.start(), *range.end()) }
}

/// The plain number a field reads: spaces ignored, a Unicode minus or a decimal comma accepted.
fn parse_plain(text: &str) -> Option<f64> {
    let text: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| {
            if c == '−' {
                '-'
            } else if c == ',' {
                '.'
            } else {
                c
            }
        })
        .collect();
    text.parse::<f64>().ok().filter(|v| v.is_finite())
}

impl Widget for NumField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Self { mut get_set, speed, range, clamp_existing, min_decimals, max_decimals, suffix, formatter, parser, pane, step_names, on_commit } =
            self;
        let id: Id = ui.next_auto_id();
        // The pane's box is a widget of its own under the text.
        let id = if pane.is_some() { id.with("text") } else { id };
        let focused = ui.is_enabled() && ui.memory_mut(|m| m.has_focus(id));
        // The text kept from the last frame; none on the first frame with the focus.
        let stored = ui.data_mut(|d| d.remove_temp::<Editing>(id));
        let stored_start = stored.as_ref().map(|e| e.start);
        let kept = if focused { stored } else { None };
        let gained_early = focused && kept.is_none();

        // How many decimals to show: as many as the step needs, up to the field's maximum.
        let aim = f64::from(ui.input(|i| i.aim_radius()));
        let auto = (aim / speed.abs()).log10().ceil().clamp(0.0, 15.0) as usize;
        let most = max_decimals.unwrap_or(auto + 2).max(min_decimals);
        let auto = auto.clamp(min_decimals, most);

        let before = get_set(None);
        let mut value = before;
        if clamp_existing {
            value = clamp_to(value, &range);
        }
        if value != before {
            get_set(Some(value));
        }
        let format = |v: f64| match &formatter {
            Some(f) => f(v, auto..=most),
            None => egui::emath::format_with_decimals_in_range(v, auto..=most),
        };
        let parse = |t: &str| match &parser {
            Some(p) => p(t),
            None => parse_plain(t.trim().strip_suffix(suffix.trim()).unwrap_or(t)),
        };
        let shown = format!("{}{suffix}", format(value));

        // The arrow keys step the value while the field has the focus.
        let mut kept_stale = false;
        if focused {
            let steps = ui.input_mut(|i| {
                i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as f64 - i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as f64
            });
            if steps != 0.0 {
                value = clamp_to(egui::emath::round_to_decimals(value + speed * steps, auto), &range);
                get_set(Some(value));
                kept_stale = true;
            }
        }
        let shown = if value == before { shown } else { format!("{}{suffix}", format(value)) };

        let editing = kept.filter(|e| e.value == value && !kept_stale);
        // Where Escape goes back to: the value when editing began (kept even in the frame egui took the focus).
        let start = editing.as_ref().map(|e| e.start).or(stored_start).unwrap_or(value);
        let mut text = editing.map_or_else(|| shown.clone(), |e| e.text);

        let shown_text = shown.clone();

        // The box is as wide as the number with its unit, whether or not it has the focus.
        let font = if pane.is_some() { FontId::proportional(12.0) } else { TextStyle::Button.resolve(ui.style()) };
        let color = ui.visuals().text_color();
        let text_w = ui.painter().layout_no_wrap(shown, font.clone(), color).size().x;
        let pad = ui.spacing().button_padding;
        let inner_w = (text_w + 6.0).max(ui.spacing().interact_size.x - 2.0 * pad.x);
        let escape_key = ui.input(|i| i.key_pressed(Key::Escape));
        let edit = TextEdit::singleline(&mut text).id(id).font(font);
        let (mut response, spun) = match pane {
            Some(width) => crate::kit::number_shell(ui, width, id, step_names, |ui, w| {
                ui.add_sized(
                    egui::vec2(w, crate::kit::FIELD_H - 4.0),
                    crate::compat::centred(edit.frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(w)),
                )
            }),
            None => {
                let edit = crate::compat::middle(edit).clip_text(false).margin(pad).min_size(ui.spacing().interact_size).desired_width(inner_w);
                (ui.add(edit), 0.0)
            }
        };

        // A click gives the field the focus during this frame; a Tab gave it before the frame began.
        let gained = gained_early || (!focused && response.has_focus());
        if gained {
            // The number is selected, so typing replaces it.
            if let Some(mut state) = TextEdit::load_state(ui.ctx(), response.id) {
                let end = egui::text::CCursor::new(text.chars().count());
                state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
                state.store(ui.ctx(), response.id);
            }
        }
        if response.changed()
            && !on_commit
            && let Some(parsed) = parse(&text)
        {
            value = clamp_to(parsed, &range);
            get_set(Some(value));
        }
        // egui drops the focus itself on Escape, so the key and a focus just lost mean Escape.
        let escape = escape_key && (focused || response.lost_focus());
        if escape {
            // Escape drops what was typed and leaves the field.
            get_set(Some(start));
            ui.data_mut(|d| d.remove_temp::<Editing>(id));
            ui.memory_mut(|m| m.surrender_focus(id));
        } else if response.lost_focus() {
            ui.data_mut(|d| d.remove_temp::<Editing>(id));
            // Text left as it was shown changes nothing: it may have fewer decimals than the value.
            if text != shown_text
                && let Some(parsed) = parse(&text)
            {
                get_set(Some(clamp_to(parsed, &range)));
            }
        } else if response.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, Editing { text, value: get_set(None), start }));
        }
        // An arrow steps from the number as it stands, after anything typed was read.
        if spun != 0.0 {
            let now = get_set(None);
            get_set(Some(clamp_to(egui::emath::round_to_decimals(now + speed * spun, auto), &range)));
        }

        // The text box reports every key; an edit that waits for its end has changed nothing yet.
        if on_commit {
            response.flags.set(egui::response::Flags::CHANGED, false);
        }
        if get_set(None) != before {
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
#[path = "num_field_tests.rs"]
mod tests;
