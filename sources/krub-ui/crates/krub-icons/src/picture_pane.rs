//! The picture pane, the same in every KrubOffice app (owner, 2026-12-22): Picture (adjusting,
//! cropping, compressing), Style (an app that has picture styles) and Size and Arrange, which is
//! the shape pane's ([`crate::shape_pane`]). The app draws its own commands with the shared
//! controls and the parts here ([`crop`], [`compress`], [`styles`]).

use egui::Ui;

use crate::kit::{self, Choice, Pic, Pill, Tile};
use crate::shape_pane::{Caps, Edit, Host, Number, Pane, Values};

/// The sub-panels, in the segmented control's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Picture,
    Style,
    SizePosition,
}

impl Tab {
    /// The tabs of an app, with Style only where it has picture styles.
    pub fn shown(style: bool) -> Vec<Tab> {
        if style { vec![Tab::Picture, Tab::Style, Tab::SizePosition] } else { vec![Tab::Picture, Tab::SizePosition] }
    }

    fn icon(self) -> &'static str {
        match self {
            Tab::Picture => "picture",
            Tab::Style => "effects",
            Tab::SizePosition => "size",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Tab::Picture => "Picture",
            Tab::Style => "Styles",
            Tab::SizePosition => "Size and Arrange",
        }
    }
}

/// The app's side of the picture pane, besides the shape pane's [`Host`].
pub trait PictureHost: Host {
    /// The Picture sub-panel's sections.
    fn picture(&mut self, ui: &mut Ui);
    /// The Style sub-panel's sections.
    fn style(&mut self, _ui: &mut Ui) {}
    /// This as the shape pane's host.
    fn as_host(&mut self) -> &mut dyn Host;
}

/// The English names the module shows, for the apps' translation tables.
pub const NAMES: [&str; 19] = [
    "Picture",
    "Styles",
    "Size and Arrange",
    "Crop",
    "Reset Crop",
    "Left",
    "Right",
    "Top",
    "Bottom",
    "Compress",
    "Resolution",
    "High quality (330 ppi)",
    "Print (220 ppi)",
    "Web (150 ppi)",
    "E-mail (96 ppi)",
    "Apply only to this picture",
    "Delete cropped areas of pictures",
    "Increase",
    "Decrease",
];

fn tab_id(tabs: &[Tab]) -> egui::Id {
    crate::pane_ui::id(("krub_picture_tab", tabs.len()))
}

/// Shows sub-panel `tab` next time (as a click on it does).
pub fn set_tab(ctx: &egui::Context, style: bool, tab: Tab) {
    let tabs = Tab::shown(style);
    if let Some(i) = tabs.iter().position(|t| *t == tab) {
        ctx.data_mut(|d| d.insert_persisted(tab_id(&tabs), i));
    }
}

/// The sub-panel shown now.
pub fn current_tab(ctx: &egui::Context, style: bool) -> Tab {
    let tabs = Tab::shown(style);
    let i = ctx.data_mut(|d| *d.get_persisted_mut_or(tab_id(&tabs), 0usize));
    tabs.get(i).copied().unwrap_or(Tab::Picture)
}

/// The segmented control and the chosen sub-panel. `v` and `caps` are the shape pane's, for Size
/// and Arrange. Returns this frame's edits there.
pub fn show(ui: &mut Ui, v: &Values, caps: Caps, style: bool, tr: &dyn Fn(&str) -> String, host: &mut dyn PictureHost) -> Vec<Edit> {
    let tabs = Tab::shown(style);
    let segments: Vec<crate::pane_ui::Segment> = tabs.iter().map(|t| crate::pane_ui::Segment { icon: t.icon(), label: tr(t.name()) }).collect();
    let picked = crate::pane_ui::segmented(ui, tab_id(&tabs), &segments, 0);
    let live = !v.locked;
    match tabs.get(picked).copied().unwrap_or(Tab::Picture) {
        Tab::Picture => {
            ui.add_enabled_ui(live, |ui| host.picture(ui));
            Vec::new()
        }
        Tab::Style => {
            ui.add_enabled_ui(live, |ui| host.style(ui));
            Vec::new()
        }
        Tab::SizePosition => {
            let mut p = Pane { v, caps, tr, host: host.as_host(), edits: Vec::new() };
            p.size_and_arrange(ui);
            p.edits
        }
    }
}

/// A section of the pane, open at first; its folding is kept under `key`.
pub fn section(ui: &mut Ui, key: &str, title: &str, add: impl FnOnce(&mut Ui)) {
    crate::pane_ui::section(ui, crate::pane_ui::id(("krub_picture_section", key)), title, true, add);
}

/// What was done in [`crop`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CropEdit {
    /// The Crop button: start or end cropping on the page.
    Mode,
    Reset,
    /// Side 0 left, 1 top, 2 right or 3 bottom, cut by this percentage.
    Side(usize, f32),
}

/// Crop: the button for cropping on the page (gold while `cropping`) and Reset, then how much is
/// cut off each side in percent, two sides to a line. `sides` is left, top, right, bottom in
/// percent; `max` the most a side may lose; `number` draws the app's box.
pub fn crop(
    ui: &mut Ui,
    tr: &dyn Fn(&str) -> String,
    sides: [f32; 4],
    max: f32,
    cropping: bool,
    number: &mut dyn FnMut(&mut Ui, Number) -> Option<f32>,
) -> Option<CropEdit> {
    let mut edit = None;
    let w = kit::col_w(ui, 2);
    kit::grid(ui, |ui| {
        if Pill::new(&tr("Crop")).icon("crop").on(cropping).width(w).show(ui).clicked() {
            edit = Some(CropEdit::Mode);
        }
        if Pill::new(&tr("Reset Crop")).icon("picReset").width(w).show(ui).clicked() {
            edit = Some(CropEdit::Reset);
        }
    });
    let steps = [tr("Increase"), tr("Decrease")];
    for pair in [[(0, "Left", "crop_left"), (2, "Right", "crop_right")], [(1, "Top", "crop_top"), (3, "Bottom", "crop_bottom")]] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = kit::GAP;
            for (side, label, key) in pair {
                ui.allocate_ui(egui::vec2(w, kit::FIELD_H + 16.0), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let name = tr(label);
                        let label = kit::caption(ui, &name).id;
                        let value = sides.get(side).copied().unwrap_or(0.0);
                        let n = Number {
                            key,
                            label,
                            name: &name,
                            value,
                            range: 0.0..=max,
                            speed: 1.0,
                            suffix: "%",
                            enabled: true,
                            width: w,
                            steps: [&steps[0], &steps[1]],
                        };
                        if let Some(v) = number(ui, n) {
                            edit = Some(CropEdit::Side(side, v));
                        }
                    });
                });
            }
        });
    }
    edit
}

/// The choices for compressing pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compress {
    /// Pixels per inch to keep.
    pub ppi: u32,
    /// Only the selected picture.
    pub only_this: bool,
    /// Throw away what was cropped off; `None` in an app that can't crop.
    pub delete_cropped: Option<bool>,
}

/// The resolutions offered.
pub const RESOLUTIONS: [(u32, &str); 4] =
    [(330, "High quality (330 ppi)"), (220, "Print (220 ppi)"), (150, "Web (150 ppi)"), (96, "E-mail (96 ppi)")];

/// Compress: the resolution, what it applies to, and the button. `single` is whether one picture
/// is selected. `true` when the button was clicked. The app keeps `c`.
pub fn compress(ui: &mut Ui, tr: &dyn Fn(&str) -> String, c: &mut Compress, single: bool) -> bool {
    let names = RESOLUTIONS.map(|(_, n)| tr(n));
    let items: Vec<Choice<u32>> = RESOLUTIONS.iter().zip(&names).map(|((ppi, _), n)| Choice::new(*ppi, n)).collect();
    let label = tr("Resolution");
    kit::row(ui, &label, |ui, id, w| {
        let (resp, picked) = kit::choose(ui, &label, w, Some(c.ppi), "", &items);
        let _ = resp.labelled_by(id);
        if let Some(ppi) = picked {
            c.ppi = ppi;
        }
    });
    if !single {
        c.only_this = false;
    }
    ui.add_enabled_ui(single, |ui| kit::check(ui, &mut c.only_this, &tr("Apply only to this picture")));
    if let Some(delete) = &mut c.delete_cropped {
        kit::check(ui, delete, &tr("Delete cropped areas of pictures"));
    }
    Pill::new(&tr("Compress")).icon("compress-pictures").centred().show(ui).clicked()
}

/// Picture styles as tiles in three columns, `(name, picture, on)`; the one clicked.
pub fn styles(ui: &mut Ui, items: &[(&str, Pic, bool)]) -> Option<usize> {
    let w = kit::col_w(ui, 3);
    let mut picked = None;
    kit::grid(ui, |ui| {
        for (i, (name, pic, on)) in items.iter().enumerate() {
            if Tile::new(name, *pic).on(*on).width(w).show(ui).clicked() {
                picked = Some(i);
            }
        }
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_without_styles_shows_no_empty_tab() {
        assert_eq!(Tab::shown(false), [Tab::Picture, Tab::SizePosition]);
        assert_eq!(Tab::shown(true).len(), 3);
        for t in Tab::shown(true) {
            assert!(NAMES.contains(&t.name()));
        }
        for (_, n) in RESOLUTIONS {
            assert!(NAMES.contains(&n));
        }
    }
}
