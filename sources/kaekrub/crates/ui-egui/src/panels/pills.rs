//! KaeKrub: the controls every side panel is made of, in the look KrubOffice's panels share: collapsible sections,
//! pill buttons two to a line, a joined strip for a choice, and the solid red pill of a panel's main action.

use craft::behavior::IconId;
use craft::theme::Variant;
use craft::theme::variant::{Emphasis, Tone};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::contract::{Props as _, Show as _, Sizing, clicked};
use craft::ui::primitives::{HAlign, IconSpec};
use egui::{FontId, Response, Ui};
use krub_icons::{kit, pane_ui};

use crate::chrome::ribbon::{CARD, icon_of};

/// The gap between two pills of a line.
const GAP: f32 = 6.0;
/// What a pill takes beside its label: its padding, its icon and the gap between them.
const BESIDE_LABEL: f32 = 52.0;

/// Where a section last ended, and in which kind of run: a measuring run draws where the real one will.
#[derive(Clone, Copy, PartialEq)]
struct SectionEnd {
    pass: u64,
    layer: egui::LayerId,
    measuring: bool,
}

/// A section under its heading (a short gold bar, the title in the app's colour, a chevron), which a click on the
/// heading closes and opens. A hairline keeps it apart from the section above it.
pub(crate) fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    const HEADING: f32 = 26.0;
    let key = pane_ui::id(("kaekrub-section", title));
    let last = pane_ui::id("kaekrub-section-end");
    let here = SectionEnd { pass: ui.ctx().cumulative_pass_nr(), layer: ui.layer_id(), measuring: ui.is_sizing_pass() };
    let follows = ui.data(|d| d.get_temp::<SectionEnd>(last)) == Some(here);
    let mut open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(true);
    let c = kit::Colors::of(ui);
    let width = ui.available_width().max(1.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if follows {
            ui.add_space(6.0);
            let (line, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
            ui.painter().rect_filled(line, 0.0, c.hairline);
            ui.add_space(6.0);
        }
        let (row, response) = ui.allocate_exact_size(egui::vec2(width, HEADING), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_expanded(open));
        ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(row.left(), row.center().y - 8.0), egui::vec2(3.0, 16.0)), 1.5, c.bar);
        let font = FontId::new(12.5, egui::FontFamily::Name("semibold".into()));
        let text = egui::Rect::from_min_max(egui::pos2(row.left() + 10.0, row.top()), egui::pos2(row.right() - 22.0, row.bottom()));
        let size = kit::fit_size(ui, title, font.size, text.width());
        ui.painter().text(text.left_center(), egui::Align2::LEFT_CENTER, title, FontId { size, ..font }, c.heading);
        let chevron = egui::Rect::from_center_size(egui::pos2(row.right() - 8.0, row.center().y), egui::vec2(14.0, 14.0));
        let ink = if response.hovered() { c.text } else { c.muted };
        krub_icons::paint_named(ui.painter(), chevron, if open { "chevron-down" } else { "chevron-right" }, ink, false, false);
        if response.has_focus() {
            ui.painter().rect_stroke(row, 6.0, egui::Stroke::new(1.0, c.gold_border), egui::StrokeKind::Inside);
        }
        if response.clicked() {
            open = !open;
            ui.data_mut(|d| d.insert_temp(key, open));
        }
        if open {
            ui.add_space(4.0);
        }
    });
    if open {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = GAP;
            add(ui);
        });
    }
    ui.data_mut(|d| d.insert_temp(last, here));
}

/// A pill of [`tools`].
pub(crate) struct Tool {
    /// The command it runs, or the name of what it does: its icon is the ribbon's for it.
    pub id: &'static str,
    /// The icon of a tool the ribbon does not have.
    pub icon: &'static str,
    pub label: String,
    pub tooltip: String,
    pub enabled: bool,
    /// Whether its tool is in hand.
    pub on: bool,
}

impl Tool {
    pub fn new(id: &'static str, icon: &'static str, label: impl Into<String>) -> Tool {
        let label = label.into();
        Tool { id, icon, tooltip: label.clone(), label, enabled: true, on: false }
    }

    pub fn enabled(mut self, enabled: bool) -> Tool {
        self.enabled = enabled;
        self
    }

    pub fn on(mut self, on: bool) -> Tool {
        self.on = on;
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Tool {
        self.tooltip = tooltip.into();
        self
    }

    /// The ribbon's icon for its command, or else its own.
    fn icon(&self) -> &'static str {
        icon_of(self.id).unwrap_or(self.icon)
    }

    fn show(&self, ui: &mut Ui) -> Response {
        Button::new(self.label.clone())
            .variant(CARD)
            .icon(IconSpec::svg(IconId::new(self.icon())))
            .tooltip(self.tooltip.clone())
            .selected(self.on)
            .sizing(Sizing::FillWidth)
            .align(HAlign::Start)
            .enabled(self.enabled)
            .show(ui)
            .response
    }
}

/// Pills two to a line; one whose label needs more room has a line of its own, and the next short one takes the free
/// half beside a short one. Returns the one clicked.
pub(crate) fn tools(ui: &mut Ui, items: &[Tool]) -> Option<usize> {
    tools_with(ui, items, |_, _, _| {})
}

/// [`tools`], with what `each` adds to a pill, by its place in `items`: the menu one opens.
pub(crate) fn tools_with(ui: &mut Ui, items: &[Tool], mut each: impl FnMut(&mut Ui, usize, &Response)) -> Option<usize> {
    let half = (ui.available_width() - GAP) / 2.0;
    let ink = ui.visuals().text_color();
    let short =
        |ui: &Ui, tool: &Tool| ui.painter().layout_no_wrap(tool.label.clone(), FontId::proportional(13.0), ink).size().x + BESIDE_LABEL <= half;
    let mut lines: Vec<(usize, Option<usize>, bool)> = Vec::new();
    for (at, tool) in items.iter().enumerate() {
        if !short(ui, tool) {
            lines.push((at, None, false));
        } else if let Some(line) = lines.iter_mut().find(|(_, second, short)| *short && second.is_none()) {
            line.1 = Some(at);
        } else {
            lines.push((at, None, true));
        }
    }
    let mut picked = None;
    let mut show = |ui: &mut Ui, at: usize| {
        let Some(tool) = items.get(at) else { return };
        let response = tool.show(ui);
        each(ui, at, &response);
        if clicked(&response) {
            picked = Some(at);
        }
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(GAP, GAP);
        for (first, second, short) in lines {
            if !short {
                show(ui, first);
                continue;
            }
            ui.columns(2, |cols| {
                for (col, at) in cols.iter_mut().zip([Some(first), second]) {
                    if let Some(at) = at {
                        show(col, at);
                    }
                }
            });
        }
    });
    picked
}

/// Check boxes under each other, closer than the panel's other controls.
pub(crate) fn checks(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

/// Tools as icon buttons in one joined strip across the panel. Returns the one clicked.
pub(crate) fn icons(ui: &mut Ui, items: &[Tool]) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    const HEIGHT: f32 = 30.0;
    let c = kit::Colors::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEIGHT), egui::Sense::hover());
    ui.painter().rect_filled(rect, HEIGHT / 2.0, c.track);
    let width = rect.width() / items.len() as f32;
    let mut picked = None;
    for (at, tool) in items.iter().enumerate() {
        let place = egui::Rect::from_min_size(egui::pos2(rect.left() + width * at as f32, rect.top()), egui::vec2(width, HEIGHT));
        let mut slot = ui.new_child(
            egui::UiBuilder::new().max_rect(place).layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)).id_salt(tool.id),
        );
        let button = IconButton::new(IconSpec::svg(IconId::new(tool.icon())));
        if button.label(tool.tooltip.clone()).selected(tool.on).enabled(tool.enabled).show(&mut slot).clicked() {
            picked = Some(at);
        }
    }
    picked
}

/// A pill across the panel, its label in the middle.
pub(crate) fn wide(ui: &mut Ui, icon: &'static str, label: &str, enabled: bool) -> bool {
    action(ui, Some(icon), label, enabled, CARD)
}

/// The panel's main action: a solid red pill across it.
pub(crate) fn primary(ui: &mut Ui, icon: Option<&'static str>, label: &str, enabled: bool) -> bool {
    action(ui, icon, label, enabled, Variant::look(Emphasis::Solid, Tone::Accent))
}

fn action(ui: &mut Ui, icon: Option<&'static str>, label: &str, enabled: bool, variant: Variant) -> bool {
    let mut button = Button::new(label.to_owned()).variant(variant).sizing(Sizing::FillWidth).align(HAlign::Center).enabled(enabled);
    if let Some(icon) = icon {
        button = button.icon(IconSpec::svg(IconId::new(icon)));
    }
    button.show(ui).clicked()
}

/// Two actions side by side at a panel's end: a quiet one, then the main one. Returns the one clicked.
pub(crate) fn ending(ui: &mut Ui, quiet: (&str, bool), main: (&str, bool)) -> Option<usize> {
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.columns(2, |cols| {
            if let [left, right] = cols {
                if action(left, None, quiet.0, quiet.1, CARD) {
                    picked = Some(0);
                }
                if primary(right, None, main.0, main.1) {
                    picked = Some(1);
                }
            }
        });
    });
    picked
}

/// A choice as one strip of equal parts across the panel, the one in force in gold. Returns the one clicked.
pub(crate) fn choice(ui: &mut Ui, name: &str, labels: &[&str], current: usize) -> Option<usize> {
    let slots: Vec<kit::Slot> = labels.iter().enumerate().map(|(i, label)| kit::Slot::text(label, i == current)).collect();
    let width = ui.available_width();
    kit::strip(ui, pane_ui::id(("kaekrub-choice", name)), width, &slots)
}

/// A quiet line of help, wrapped to the panel.
pub(crate) fn note(ui: &mut Ui, text: &str) {
    let color = kit::Colors::of(ui).muted;
    ui.add(egui::Label::new(egui::RichText::new(text).size(11.5).color(color)).wrap());
}
