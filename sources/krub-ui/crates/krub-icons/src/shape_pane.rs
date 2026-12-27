//! The object (shape, text box) pane, the same in every KrubOffice app (owner, 2026-11-16; after
//! LibreOffice's object Properties sidebar). Sub-panels chosen with a segmented control
//! ([`crate::pane_ui`]): Fill and Line (Fill, Line), Effects (Shadow, Glow, Soft Edges), Text (an
//! app that has one) and Size and Arrange, each section under a heading that folds it, made of
//! the shared controls ([`crate::kit`]).
//!
//! An app passes the selected object's current [`Values`], the rows it can store ([`Caps`]: a
//! row it can't store is left out, never shown as a button that does nothing), a translator for
//! the English names, and a [`Host`] that draws what differs in each app (colour menus, the shadow
//! presets) and adds the app's own rows and sections at the places it is asked ([`Place`]). [`sections`] returns the [`Edit`]s the person made this
//! frame; the app runs them as its own commands. Every change applies at once (no OK button).
//! The apps run different egui versions, so this uses only what they share.

use egui::{Ui, vec2};

/// What the app can store for the selected object; rows it can't are left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// Area: the fill colour and its transparency.
    pub area: bool,
    /// Line: style, thickness and colour.
    pub line: bool,
    /// Line › Transparency.
    pub line_transparency: bool,
    /// Line › Arrow styles (lines and connectors).
    pub arrows: bool,
    /// Effect: shadow, glow and soft edges.
    pub effects: bool,
    /// Position and Size › Rotation.
    pub rotation: bool,
    /// Position and Size › Flip.
    pub flip: bool,
    /// Position and Size › Align: left, centre, right.
    pub align: bool,
    /// Position and Size › Align also offers top, middle, bottom.
    pub align_vertical: bool,
    /// Position and Size › Arrange: the stacking order.
    pub arrange: bool,
    /// The Text sub-panel, which the app draws ([`Place::Text`]).
    pub text: bool,
    /// Line › Line style also lists square dots and long dashes with dots.
    pub more_dashes: bool,
}

impl Caps {
    /// Every row.
    pub const ALL: Caps = Caps {
        area: true,
        line: true,
        line_transparency: true,
        arrows: true,
        effects: true,
        rotation: true,
        flip: true,
        align: true,
        align_vertical: true,
        arrange: true,
        text: false,
        more_dashes: false,
    };
}

/// An outline's dash, in the order Line style lists them after None.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dash {
    #[default]
    Solid,
    Dotted,
    Dashed,
    LongDash,
    DashDot,
    SquareDot,
    LongDashDot,
}

impl Dash {
    /// The dashes every app lists, in order.
    pub const ALL: [Dash; 5] = [Dash::Solid, Dash::Dotted, Dash::Dashed, Dash::LongDash, Dash::DashDot];

    /// The dashes an app with `caps` lists.
    pub fn shown(caps: Caps) -> Vec<Dash> {
        let mut v = Dash::ALL.to_vec();
        if caps.more_dashes {
            v.extend([Dash::SquareDot, Dash::LongDashDot]);
        }
        v
    }

    /// The English name the apps translate.
    pub fn name(self) -> &'static str {
        match self {
            Dash::Solid => "Solid",
            Dash::Dotted => "Dotted",
            Dash::Dashed => "Dashed",
            Dash::LongDash => "Long dash",
            Dash::DashDot => "Dash dot",
            Dash::SquareDot => "Square dot",
            Dash::LongDashDot => "Long dash dot",
        }
    }

    /// How it is drawn in the Line style list.
    pub fn look(self) -> crate::line_style::Look {
        use crate::line_style::Look;
        match self {
            Dash::Solid => Look::Solid,
            Dash::Dotted => Look::Dotted,
            Dash::Dashed => Look::Dashed,
            Dash::LongDash => Look::LongDash,
            Dash::DashDot => Look::DashDot,
            Dash::SquareDot => Look::SquareDot,
            Dash::LongDashDot => Look::LongDashDot,
        }
    }
}

/// The selected object's current values. Sizes are in the app's display unit (`size_suffix`);
/// thicknesses and radii in points; transparencies and angles in percent and degrees.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values {
    /// Locked: every row is greyed except the app's Lock button ([`Place::Lock`]).
    pub locked: bool,
    /// A line or connector: no Area, and arrows.
    pub open: bool,
    pub has_fill: bool,
    pub fill_transparency: f32,
    pub has_line: bool,
    pub dash: Dash,
    pub thickness: f32,
    pub line_transparency: f32,
    pub arrow_start: bool,
    pub arrow_end: bool,
    pub has_glow: bool,
    pub glow_radius: f32,
    pub glow_transparency: f32,
    pub soft_edge: f32,
    pub width: f32,
    pub height: f32,
    /// The display unit after a size: " in", " cm"…
    pub size_suffix: String,
    /// The largest width or height the app stores, in the display unit.
    pub size_max: f32,
    pub rotation: f32,
    /// Keep ratio, the app's remembered choice.
    pub keep_ratio: bool,
    /// A rounded rectangle's corner radius, in the display unit; `None` for any other shape (no
    /// Corner radius row).
    pub corner: Option<f32>,
    /// The largest corner radius (half the shorter side, round ends), in the display unit.
    pub corner_max: f32,
}

/// A change the person made, for the app to run as its own command.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    FillTransparency(f32),
    /// Line style › None.
    LineNone,
    LineDash(Dash),
    Thickness(f32),
    LineTransparency(f32),
    ArrowStart(bool),
    ArrowEnd(bool),
    /// 0 removes the glow.
    GlowRadius(f32),
    GlowTransparency(f32),
    /// 0 removes the soft edges.
    SoftEdge(f32),
    /// In the display unit; with Keep ratio the app scales the other side.
    Width(f32),
    Height(f32),
    KeepRatio(bool),
    Rotation(f32),
    /// A rounded rectangle's corner radius, in the display unit (0: square corners).
    CornerRadius(f32),
    FlipVertical,
    FlipHorizontal,
    /// left, center, right, top, middle or bottom.
    Align(&'static str),
    /// bringToFront, bringForward, sendBackward or sendToBack.
    Order(&'static str),
}

/// A colour box the app draws (its own palette).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Fill,
    Line,
    Glow,
}

/// Where an app adds its own rows and sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Rows at the end of the Line section.
    Line,
    /// Sections after Line.
    FillLine,
    /// Rows under the shadow presets.
    Shadow,
    /// Rows at the end of Glow.
    Glow,
    /// Rows at the end of Soft Edges.
    SoftEdges,
    /// Sections at the end of Effects.
    Effects,
    /// The whole Text sub-panel.
    Text,
    /// Rows at the end of the Size section.
    Size,
    /// Rows in Arrange after the stacking order.
    Arrange,
    /// Arrange's last row, Lock and Alt Text: drawn live also while the object is locked.
    Lock,
    /// Sections at the end of Size and Arrange.
    SizePosition,
}

/// What each app draws its own way.
pub trait Host {
    /// A colour field for `slot`, as wide as there is room for, which runs the app's command when
    /// a colour is picked.
    fn color(&mut self, ui: &mut Ui, slot: Slot, enabled: bool);
    /// The shadow presets, as tiles in even columns.
    fn shadow(&mut self, ui: &mut Ui);
    /// Whether the app can run `op` now: `flip`, `align` or `order`.
    fn enabled(&mut self, _op: &str) -> bool {
        true
    }
    /// The app's own Fill section in place of the shared colour and transparency; `false`: none.
    fn fill(&mut self, _ui: &mut Ui) -> bool {
        false
    }
    /// The app's own rows or sections at `place`.
    fn extra(&mut self, _ui: &mut Ui, _place: Place) {}
    /// A number box `n.width` across; `Some(v)` when the person changed it. The app's own reading
    /// of a typed number (its units, its decimal sign); [`number_field`] otherwise.
    fn number(&mut self, ui: &mut Ui, n: Number) -> Option<f32> {
        number_field(ui, n)
    }
}

/// The English names the module shows, for the apps' translation tables.
pub const NAMES: [&str; 57] = [
    "Fill and Line",
    "Effects",
    "Size and Position",
    "Size and Arrange",
    "Text",
    "Increase",
    "Decrease",
    "Shadow",
    "Size",
    "Arrange",
    "Fill",
    "Line",
    "Effect",
    "Position and Size",
    "Fill:",
    "Transparency:",
    "Line style:",
    "None",
    "Solid",
    "Dotted",
    "Dashed",
    "Long dash",
    "Dash dot",
    "Square dot",
    "Long dash dot",
    "Thickness:",
    "Color:",
    "Arrow styles:",
    "Line start",
    "Line end",
    "Glow",
    "Radius:",
    "Soft Edges",
    "Width:",
    "Height:",
    "Keep ratio",
    "Rotation:",
    "Corner radius:",
    "Flip:",
    "Vertically",
    "Horizontally",
    "Align:",
    "Left",
    "Center",
    "Right",
    "Top",
    "Middle",
    "Bottom",
    "Align Objects Left",
    "Align Objects Center",
    "Align Objects Right",
    "Align Objects Top",
    "Align Objects Middle",
    "Align Objects Bottom",
    "Arrange:",
    "Bring to Front",
    "Send to Back",
];

/// The label shown beside a rounded rectangle's corner handle while it is dragged: the row's
/// name and `number`, the app's own text for the Corner radius box ("0.85 cm"), so the two read
/// the same.
pub fn corner_readout_text(tr: &dyn Fn(&str) -> String, number: &str) -> String {
    format!("{} {number}", tr("Corner radius"))
}

/// Draw `text` as a small dark label beside the corner handle at `at` (screen points): above and
/// to the right of it, below it where there is no room above, kept inside the painter's clip.
pub fn paint_corner_readout(painter: &egui::Painter, at: egui::Pos2, text: String) {
    // pane_guard: a label on the page, not in the pane
    let white = egui::Color32::WHITE;
    let galley = painter.layout_no_wrap(text, egui::FontId::proportional(12.0), white);
    let (pad, gap) = (5.0, 10.0);
    let size = galley.size() + vec2(pad * 2.0, pad);
    let clip = painter.clip_rect();
    let mut min = egui::pos2(at.x + gap, at.y - gap - size.y);
    if min.y < clip.min.y {
        min.y = at.y + gap;
    }
    min.x = min.x.min(clip.max.x - size.x).max(clip.min.x);
    let rect = egui::Rect::from_min_size(min, size);
    // pane_guard: a label on the page, not in the pane
    painter.rect_filled(rect, egui::CornerRadius::same(4), egui::Color32::from_rgba_unmultiplied(28, 28, 32, 232));
    painter.galley(rect.min + vec2(pad, pad / 2.0), galley, white);
}

/// A section under a shaded heading that folds it ([`crate::pane_ui::section`]); `key` keeps
/// its folding apart from the other sections'.
fn section(ui: &mut Ui, key: &str, title: String, open: bool, add: impl FnOnce(&mut Ui)) {
    crate::pane_ui::section(ui, crate::pane_ui::id(("krub_shape_section", key)), &title, open, add);
}

/// The sub-panels, in the segmented control's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    FillLine,
    Effects,
    Text,
    SizePosition,
}

impl Tab {
    /// The tabs an app with `caps` shows: one with nothing in it is left out.
    pub fn shown(caps: Caps) -> Vec<Tab> {
        let mut v = Vec::new();
        if caps.area || caps.line {
            v.push(Tab::FillLine);
        }
        if caps.effects {
            v.push(Tab::Effects);
        }
        if caps.text {
            v.push(Tab::Text);
        }
        v.push(Tab::SizePosition);
        v
    }

    fn icon(self) -> &'static str {
        match self {
            Tab::FillLine => "shape-fill",
            Tab::Effects => "effects",
            Tab::Text => "fontcolor",
            Tab::SizePosition => "size",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Tab::FillLine => "Fill and Line",
            Tab::Effects => "Effects",
            Tab::Text => "Text",
            Tab::SizePosition => "Size and Arrange",
        }
    }
}

/// One number box of the pane, for [`Host::number`].
pub struct Number<'a> {
    /// A key unique to the box ("fill_transparency", "width"…).
    pub key: &'static str,
    /// The row's label (its response id), which names the box for assistive technology.
    pub label: egui::Id,
    /// The row's translated name without the colon.
    pub name: &'a str,
    pub value: f32,
    pub range: std::ops::RangeInclusive<f32>,
    /// What one click on an arrow adds or takes away.
    pub speed: f32,
    pub suffix: &'a str,
    pub enabled: bool,
    /// How wide the box is.
    pub width: f32,
    /// The arrows' names: Increase, Decrease.
    pub steps: [&'a str; 2],
}

/// The shared number box ([`crate::num_field::NumField`]) for `n`.
pub fn number_field(ui: &mut Ui, n: Number) -> Option<f32> {
    let mut v = n.value;
    let field = crate::num_field::NumField::new(&mut v)
        .range(n.range)
        .clamp_existing_to_range(false)
        .speed(n.speed)
        .max_decimals(2)
        .suffix(n.suffix)
        .pane(n.width, n.steps);
    let r = ui.add_enabled(n.enabled, field).labelled_by(n.label);
    r.changed().then_some(v)
}

/// The id under which the chosen sub-panel is kept, for a pane showing these tabs.
fn tab_id(tabs: &[Tab]) -> egui::Id {
    crate::pane_ui::id(("krub_shape_tab", tabs.len()))
}

/// The sub-panel the pane shows for `caps`.
pub fn current_tab(ctx: &egui::Context, caps: Caps) -> Tab {
    let tabs = Tab::shown(caps);
    let i = ctx.data_mut(|d| *d.get_persisted_mut_or(tab_id(&tabs), 0usize));
    tabs.get(i).copied().unwrap_or(Tab::SizePosition)
}

/// Shows sub-panel `tab` next time (as a click on it does), when a pane with `caps` has it.
pub fn set_tab(ctx: &egui::Context, caps: Caps, tab: Tab) {
    let tabs = Tab::shown(caps);
    if let Some(i) = tabs.iter().position(|t| *t == tab) {
        ctx.data_mut(|d| d.insert_persisted(tab_id(&tabs), i));
    }
}

/// What the rows need: the values, the translator, the app and the edits made.
pub(crate) struct Pane<'a> {
    pub v: &'a Values,
    pub caps: Caps,
    pub tr: &'a dyn Fn(&str) -> String,
    pub host: &'a mut dyn Host,
    pub edits: Vec<Edit>,
}

/// The segmented control and the chosen sub-panel's sections. Returns this frame's edits.
pub fn sections(ui: &mut Ui, v: &Values, caps: Caps, tr: &dyn Fn(&str) -> String, host: &mut dyn Host) -> Vec<Edit> {
    let tabs = Tab::shown(caps);
    let segments: Vec<crate::pane_ui::Segment> = tabs.iter().map(|t| crate::pane_ui::Segment { icon: t.icon(), label: tr(t.name()) }).collect();
    let picked = crate::pane_ui::segmented(ui, tab_id(&tabs), &segments, 0);
    part(ui, v, caps, tr, host, tabs.get(picked).copied().unwrap_or(Tab::SizePosition))
}

/// The sections of one sub-panel, without the segmented control: for a pane that shows them in a
/// sub-panel of its own (a picture's outline and effects under Styles).
pub fn part(ui: &mut Ui, v: &Values, caps: Caps, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, tab: Tab) -> Vec<Edit> {
    let mut p = Pane { v, caps, tr, host, edits: Vec::new() };
    match tab {
        Tab::FillLine => {
            if caps.area && !v.open {
                p.section(ui, "fill", "Fill", |p, ui| {
                    if !p.host.fill(ui) {
                        p.color(ui, "Fill:", Slot::Fill, true);
                        if let Some(t) = p.number(ui, "Transparency:", "fill_transparency", v.fill_transparency, 0.0..=100.0, 1.0, "%", v.has_fill) {
                            p.edits.push(Edit::FillTransparency(t));
                        }
                    }
                });
            }
            if caps.line {
                p.section(ui, "line", "Line", |p, ui| p.line(ui));
            }
            p.sections_at(ui, Place::FillLine);
        }
        Tab::Effects => {
            p.section(ui, "shadow", "Shadow", |p, ui| {
                p.host.shadow(ui);
                p.host.extra(ui, Place::Shadow);
            });
            p.section(ui, "glow", "Glow", |p, ui| p.glow(ui));
            p.section(ui, "soft", "Soft Edges", |p, ui| {
                if let Some(r) = p.number(ui, "Radius:", "soft_edge", v.soft_edge, 0.0..=100.0, 0.5, " pt", true) {
                    p.edits.push(Edit::SoftEdge(r));
                }
                p.host.extra(ui, Place::SoftEdges);
            });
            p.sections_at(ui, Place::Effects);
        }
        Tab::Text => p.sections_at(ui, Place::Text),
        Tab::SizePosition => p.size_and_arrange(ui),
    }
    p.edits
}

/// The Arrange section alone, for an object whose pane has its own sub-panels (a table, a diagram).
/// Returns this frame's edits.
pub fn arrange(ui: &mut Ui, v: &Values, caps: Caps, tr: &dyn Fn(&str) -> String, host: &mut dyn Host) -> Vec<Edit> {
    let mut p = Pane { v, caps, tr, host, edits: Vec::new() };
    p.arrange_section(ui);
    p.edits
}

impl Pane<'_> {
    /// A section whose rows are greyed while the object is locked.
    pub fn section(&mut self, ui: &mut Ui, key: &'static str, title: &str, add: impl FnOnce(&mut Self, &mut Ui)) {
        let live = !self.v.locked;
        let title = (self.tr)(title);
        section(ui, key, title, true, |ui| {
            ui.add_enabled_ui(live, |ui| add(self, ui));
        });
    }

    fn sections_at(&mut self, ui: &mut Ui, place: Place) {
        let live = !self.v.locked;
        ui.add_enabled_ui(live, |ui| self.host.extra(ui, place));
    }

    fn color(&mut self, ui: &mut Ui, label: &str, slot: Slot, enabled: bool) {
        crate::kit::row(ui, (self.tr)(label).trim_end_matches(':'), |ui, _, _| self.host.color(ui, slot, enabled));
    }

    /// A row with a number box; the label is `label` without its colon.
    #[allow(clippy::too_many_arguments)]
    pub fn number(
        &mut self,
        ui: &mut Ui,
        label: &str,
        key: &'static str,
        value: f32,
        range: std::ops::RangeInclusive<f32>,
        speed: f32,
        suffix: &str,
        enabled: bool,
    ) -> Option<f32> {
        let text = (self.tr)(label);
        let name = text.trim_end_matches(':');
        let steps = [(self.tr)("Increase"), (self.tr)("Decrease")];
        let steps = [steps[0].as_str(), steps[1].as_str()];
        crate::kit::row(ui, name, |ui, label, width| {
            self.host.number(ui, Number { key, label, name, value, range, speed, suffix, enabled, width, steps })
        })
    }

    pub fn check(&mut self, ui: &mut Ui, label: &str, on: bool) -> Option<bool> {
        let mut v = on;
        crate::kit::check(ui, &mut v, &(self.tr)(label)).changed().then_some(v)
    }

    fn line(&mut self, ui: &mut Ui) {
        let v = self.v;
        // Each style drawn as a line (owner, 2026-11-19); None (no outline) by name.
        let label = (self.tr)("Line style:");
        let label = label.trim_end_matches(':');
        let dashes = Dash::shown(self.caps);
        let names: Vec<String> = dashes.iter().map(|d| (self.tr)(d.name())).collect();
        let none = (self.tr)("None");
        let mut items = vec![crate::kit::Choice::new(None, none.as_str())];
        items.extend(dashes.iter().zip(&names).map(|(d, n)| crate::kit::Choice { value: Some(*d), name: n, line: Some(d.look()) }));
        let current = if v.has_line { Some(v.dash) } else { None };
        let picked = crate::kit::row(ui, label, |ui, id, w| {
            let (resp, picked) = crate::kit::choose(ui, label, w, Some(current), "", &items);
            let _ = resp.labelled_by(id);
            picked
        });
        match picked {
            Some(None) if v.has_line => self.edits.push(Edit::LineNone),
            Some(Some(d)) => self.edits.push(Edit::LineDash(d)),
            _ => {}
        }
        if let Some(t) = self.number(ui, "Thickness:", "thickness", v.thickness, 0.25..=72.0, 0.25, " pt", v.has_line) {
            self.edits.push(Edit::Thickness(t));
        }
        self.color(ui, "Color:", Slot::Line, true);
        if self.caps.line_transparency
            && let Some(t) = self.number(ui, "Transparency:", "line_transparency", v.line_transparency, 0.0..=100.0, 1.0, "%", v.has_line)
        {
            self.edits.push(Edit::LineTransparency(t));
        }
        if self.caps.arrows && v.open {
            let label = (self.tr)("Arrow styles:");
            crate::kit::row(ui, label.trim_end_matches(':'), |ui, _, _| {
                ui.vertical(|ui| {
                    if let Some(on) = self.check(ui, "Line start", v.arrow_start) {
                        self.edits.push(Edit::ArrowStart(on));
                    }
                    if let Some(on) = self.check(ui, "Line end", v.arrow_end) {
                        self.edits.push(Edit::ArrowEnd(on));
                    }
                });
            });
        }
        self.host.extra(ui, Place::Line);
    }

    fn glow(&mut self, ui: &mut Ui) {
        let v = self.v;
        let radius = if v.has_glow { v.glow_radius } else { 0.0 };
        if let Some(r) = self.number(ui, "Radius:", "glow_radius", radius, 0.0..=150.0, 0.5, " pt", true) {
            self.edits.push(Edit::GlowRadius(r));
        }
        self.color(ui, "Color:", Slot::Glow, v.has_glow);
        if let Some(t) = self.number(ui, "Transparency:", "glow_transparency", v.glow_transparency, 0.0..=100.0, 1.0, "%", v.has_glow) {
            self.edits.push(Edit::GlowTransparency(t));
        }
        self.host.extra(ui, Place::Glow);
    }

    /// The Size and Arrange sub-panel, the same for a shape and a picture.
    pub fn size_and_arrange(&mut self, ui: &mut Ui) {
        self.section(ui, "size", "Size", |p, ui| p.size(ui));
        self.arrange_section(ui);
        self.sections_at(ui, Place::SizePosition);
    }

    /// The Arrange section: order, flipping and aligning, the app's rows and Lock.
    fn arrange_section(&mut self, ui: &mut Ui) {
        if self.caps.flip || self.caps.align || self.caps.arrange {
            let title = (self.tr)("Arrange");
            let live = !self.v.locked;
            section(ui, "arrange", title, true, |ui| {
                ui.add_enabled_ui(live, |ui| {
                    ui.spacing_mut().item_spacing.y = crate::pane_ui::ROW_GAP;
                    self.arrange(ui);
                    self.host.extra(ui, Place::Arrange);
                });
                self.host.extra(ui, Place::Lock);
            });
        }
    }

    fn size(&mut self, ui: &mut Ui) {
        let v = self.v;
        let max = v.size_max.max(0.1);
        if let Some(w) = self.number(ui, "Width:", "width", v.width, 0.01..=max, 0.1, &v.size_suffix, true) {
            self.edits.push(Edit::Width(w));
        }
        if let Some(h) = self.number(ui, "Height:", "height", v.height, 0.01..=max, 0.1, &v.size_suffix, true) {
            self.edits.push(Edit::Height(h));
        }
        if self.caps.rotation
            && let Some(r) = self.number(ui, "Rotation:", "rotation", v.rotation, -360.0..=360.0, 1.0, "°", true)
        {
            self.edits.push(Edit::Rotation(r));
        }
        if let Some(c) = v.corner {
            let max = v.corner_max.max(0.0);
            if let Some(r) = self.number(ui, "Corner radius:", "corner", c.clamp(0.0, max), 0.0..=max, 0.1, &v.size_suffix, true) {
                self.edits.push(Edit::CornerRadius(r));
            }
        }
        if let Some(on) = self.check(ui, "Keep ratio", v.keep_ratio) {
            self.edits.push(Edit::KeepRatio(on));
        }
        self.host.extra(ui, Place::Size);
    }

    /// The stacking order, Flip and Align, in even grids of pills.
    fn arrange(&mut self, ui: &mut Ui) {
        if self.caps.arrange {
            let ops = [
                ("bring-to-front", "Bring to Front", "bringToFront"),
                ("bringForward", "Bring Forward", "bringForward"),
                ("send-to-back", "Send to Back", "sendToBack"),
                ("sendBackward", "Send Backward", "sendBackward"),
            ];
            if let Some(op) = self.pills(ui, "order", &ops) {
                self.edits.push(Edit::Order(op));
            }
        }
        if self.caps.flip {
            self.caption(ui, "Flip:");
            let ops = [("pm_flip_vertical", "Vertically", "v"), ("pm_flip_horizontal", "Horizontally", "h")];
            match self.pills(ui, "flip", &ops) {
                Some("v") => self.edits.push(Edit::FlipVertical),
                Some(_) => self.edits.push(Edit::FlipHorizontal),
                None => {}
            }
        }
        if self.caps.align {
            self.caption(ui, "Align:");
            let all = [
                ("align-obj-left", "Align Objects Left", "left"),
                ("align-obj-center", "Align Objects Center", "center"),
                ("align-obj-right", "Align Objects Right", "right"),
                ("align-obj-top", "Align Objects Top", "top"),
                ("align-obj-middle", "Align Objects Middle", "middle"),
                ("align-obj-bottom", "Align Objects Bottom", "bottom"),
            ];
            let n = if self.caps.align_vertical { 6 } else { 3 };
            let enabled = self.host.enabled("align");
            let names: Vec<String> = all.iter().take(n).map(|a| (self.tr)(a.1)).collect();
            let slots: Vec<crate::kit::Slot> = all
                .iter()
                .zip(&names)
                .map(|(a, name)| crate::kit::Slot { enabled, ..crate::kit::Slot::icon(crate::kit::Pic::Named(a.0), name, false) })
                .collect();
            let w = ui.available_width();
            if let Some((_, _, edge)) = crate::kit::strip(ui, crate::pane_ui::id("krub_shape_align"), w, &slots).and_then(|i| all.get(i)) {
                self.edits.push(Edit::Align(edge));
            }
        }
    }

    fn caption(&self, ui: &mut Ui, text: &str) {
        crate::kit::caption(ui, (self.tr)(text).trim_end_matches(':'));
    }

    /// Two columns of pills `(icon, label, value)`; the value of the one clicked.
    fn pills(&mut self, ui: &mut Ui, op: &str, items: &[(&str, &str, &'static str)]) -> Option<&'static str> {
        let enabled = self.host.enabled(op);
        let w = crate::kit::col_w(ui, 2);
        let mut picked = None;
        ui.add_enabled_ui(enabled, |ui| {
            crate::kit::grid(ui, |ui| {
                for (icon, label, value) in items {
                    if crate::kit::Pill::new(&(self.tr)(label)).icon(icon).width(w).show(ui).clicked() {
                        picked = Some(*value);
                    }
                }
            });
        });
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_and_names_are_listed_in_order() {
        assert_eq!(Dash::ALL.map(Dash::name), ["Solid", "Dotted", "Dashed", "Long dash", "Dash dot"]);
        assert_eq!(Dash::shown(Caps::ALL), Dash::ALL);
        for d in Dash::shown(Caps { more_dashes: true, ..Caps::ALL }) {
            assert!(NAMES.contains(&d.name()), "{d:?}");
        }
        for name in
            ["Fill", "Line", "Effect", "Position and Size", "Line style:", "Keep ratio", "Arrange:", "Fill and Line", "Effects", "Size and Arrange"]
        {
            assert!(NAMES.contains(&name), "{name}");
        }
    }

    #[test]
    fn effects_get_a_sub_panel_only_where_they_are_stored() {
        assert_eq!(Tab::shown(Caps::ALL), [Tab::FillLine, Tab::Effects, Tab::SizePosition]);
        assert_eq!(Tab::shown(Caps { effects: false, ..Caps::ALL }), [Tab::FillLine, Tab::SizePosition]);
        assert_eq!(Tab::shown(Caps { text: true, ..Caps::ALL }), [Tab::FillLine, Tab::Effects, Tab::Text, Tab::SizePosition]);
        assert_eq!(Tab::shown(Caps { arrange: true, ..Caps::default() }), [Tab::SizePosition], "no empty Fill and Line tab");
        for t in Tab::shown(Caps { text: true, ..Caps::ALL }) {
            assert!(NAMES.contains(&t.name()), "{:?}", t);
        }
    }
}
