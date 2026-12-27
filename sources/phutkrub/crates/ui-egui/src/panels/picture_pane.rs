//! The Picture pane (owner, 2026-12-22): [`krub_icons::picture_pane`], shared by the three apps
//! (Picture, Styles, Size and Arrange), with PhutKrub's picture commands: the former Picture
//! Format tab and the Format Shape pane's Picture page.

use deckcraft_engine::cmd::picture_style::{STYLES, look};
use deckcraft_model::ShapeKind;
use egui::Ui;
use krub_icons::kit::{self, Pic};
use krub_icons::picture_pane::{self as shared, CropEdit, PictureHost};
use krub_icons::shape_pane::{Caps, Host, Tab as ShapeTab};
use serde_json::json;

use super::rows::{command, menu, number};
use super::shape_pane::{CAPS, PhutKrub, apply, unlocked_by_banner};
use super::{SlideApp, run};
use crate::ribbon::{enabled, picture_format as menus};

/// How many styles show before More Picture Styles.
const FIRST_STYLES: usize = 6;

fn section(ui: &mut Ui, key: &str, title: &str, add: impl FnOnce(&mut Ui)) {
    shared::section(ui, key, tl!(title), add);
}

impl PhutKrub<'_> {
    fn adjust(&mut self, ui: &mut Ui) {
        let app = &mut *self.app;
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            menu(ui, "corrections", "Corrections", w, true, |ui| menus::corrections_menu(app, ui));
            menu(ui, "color-adjust", "Color", w, true, |ui| menus::color_menu(app, ui));
            menu(ui, "transparency", "Transparency", w, true, |ui| menus::transparency_menu(app, ui));
            let on = enabled(app, "picture.artisticEffect");
            menu(ui, "artistic-effects", "Artistic Effects", w, on, |ui| menus::artistic_menu(app, ui));
            let on = enabled(app, "picture.removeBackground");
            menu(ui, "remove-background", "Remove Background", w, on, |ui| menus::background_menu(app, ui));
            command(app, ui, "reset-picture", "Reset Picture", w, "picture.reset", json!({}));
        });
        let ShapeKind::Picture { fill } = &self.sh.kind else { return };
        let percent = |v: f64| (v * 1000.0).round() / 10.0;
        for (label, value, range, key) in [
            ("Brightness", fill.adjust.brightness, -100.0..=100.0, "brightness"),
            ("Contrast", fill.adjust.contrast, -100.0..=100.0, "contrast"),
            ("Saturation", fill.adjust.saturation.unwrap_or(1.0), 0.0..=400.0, "saturation"),
            ("Transparency", 1.0 - fill.alpha.unwrap_or(1.0), 0.0..=100.0, "transparency"),
        ] {
            if let Some(v) = number(ui, label, percent(value), range, 5.0, "%") {
                run(app, "picture.adjust", json!({key: v / 100.0}));
            }
        }
    }

    fn crop(&mut self, ui: &mut Ui) {
        let id = self.sh.id;
        let cropping = self.app.session.active().and_then(|d| self.app.session.tool.cropping(d)) == Some(id);
        let sides = match &self.sh.kind {
            ShapeKind::Picture { fill } => fill.crop.map(|v| (v * 100.0) as f32),
            _ => [0.0; 4],
        };
        let live = enabled(self.app, "picture.cropMode");
        let edit =
            ui.add_enabled_ui(live, |ui| shared::crop(ui, &|s| tl!(s).to_string(), sides, 95.0, cropping, &mut |ui, n| self.number(ui, n))).inner;
        let app = &mut *self.app;
        match edit {
            Some(CropEdit::Mode) => run(app, "picture.cropMode", json!({"on": !cropping, "id": id.0})),
            Some(CropEdit::Reset) => run(app, "picture.crop", json!({"left": 0.0, "top": 0.0, "right": 0.0, "bottom": 0.0, "keepSize": true})),
            Some(CropEdit::Side(side, v)) => {
                if let Some(key) = ["left", "top", "right", "bottom"].get(side) {
                    run(app, "picture.crop", json!({*key: f64::from(v) / 100.0, "keepSize": true, "ids": [id.0]}));
                }
            }
            None => {}
        }
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            menu(ui, "shapes", "Crop to Shape", w, live, |ui| menus::crop_to_shape_menu(app, ui));
            menu(ui, "crop", "Crop every side", w, live, |ui| menus::crop_even_menu(app, ui));
        });
    }

    fn compress(&mut self, ui: &mut Ui) {
        let app = &mut *self.app;
        let single = app.session.active().is_some_and(|d| d.selection.shapes.len() == 1);
        let mut c = menus::compress_choice(ui.ctx());
        let live = enabled(app, "picture.compress");
        let clicked = ui.add_enabled_ui(live, |ui| shared::compress(ui, &|s| tl!(s).to_string(), &mut c, single)).inner;
        menus::keep_compress_choice(ui.ctx(), c);
        if clicked {
            menus::compress(app, c);
        }
        if kit::Pill::new(tl!("Change Picture…")).icon("change-picture").centred().show(ui).clicked() {
            run(app, "app.changePictureDialog", json!({}));
        }
    }

    fn styles(&mut self, ui: &mut Ui) {
        let app = &mut *self.app;
        let draws: Vec<_> = STYLES
            .iter()
            .map(|(id, _)| {
                move |ui: &Ui, r: egui::Rect, _: egui::Color32| menus::paint_picture_style(ui.painter(), r.expand2(egui::vec2(8.0, 7.0)), look(id))
            })
            .collect();
        let tiles: Vec<(&str, Pic, bool)> = STYLES.iter().zip(&draws).map(|((_, name), draw)| (tl!(name), Pic::Draw(draw), false)).collect();
        let mut picked = shared::styles(ui, tiles.get(..FIRST_STYLES).unwrap_or(&tiles));
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            let r = kit::Pill::new(tl!("More Picture Styles")).icon("quick-styles").menu().width(w).show(ui);
            egui::Popup::menu(&r).show(|ui| {
                ui.set_width(300.0);
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    if let Some(i) = shared::styles(ui, &tiles) {
                        picked = Some(i);
                        ui.close();
                    }
                });
            });
            command(app, ui, "reset-picture", "Reset Style", w, "picture.style", json!({"style": "none"}));
        });
        if let Some((id, _)) = picked.and_then(|i| STYLES.get(i)) {
            run(app, "picture.style", json!({"style": id}));
        }
    }

    /// One of the Shape pane's sub-panels, for the picture's outline and effects.
    fn shape_part(&mut self, ui: &mut Ui, tab: ShapeTab) {
        let v = self.values.clone();
        // A picture's fill has its own folded section, and its outline is called a border.
        let caps = Caps { area: false, ..CAPS };
        let tr = |s: &str| tl!(if s == "Line" { "Picture Border" } else { s }).to_string();
        let edits = krub_icons::shape_pane::part(ui, &v, caps, &tr, self, tab);
        self.edits.extend(edits);
    }
}

impl PictureHost for PhutKrub<'_> {
    fn picture(&mut self, ui: &mut Ui) {
        section(ui, "adjust", "Adjust", |ui| self.adjust(ui));
        section(ui, "crop", "Crop", |ui| self.crop(ui));
        section(ui, "compress", "Compress and Change", |ui| self.compress(ui));
    }

    fn style(&mut self, ui: &mut Ui) {
        section(ui, "styles", "Picture Styles", |ui| self.styles(ui));
        self.shape_part(ui, ShapeTab::FillLine);
        self.shape_part(ui, ShapeTab::Effects);
        self.fill_section(ui);
    }

    fn as_host(&mut self) -> &mut dyn Host {
        self
    }
}

/// The Picture pane for the selected picture.
pub(crate) fn picture_pane(app: &mut SlideApp, ui: &mut Ui) {
    let picture = |d: &deckcraft_engine::DocState| {
        let shapes = d.selected_shapes();
        shapes.into_iter().find(|s| matches!(s.kind, ShapeKind::Picture { .. })).cloned()
    };
    let Some(sh) = app.session.active().and_then(picture) else { return };
    if unlocked_by_banner(app, ui, sh.locked) {
        return;
    }
    let mut host = PhutKrub::new(app, ui, sh, true);
    let v = host.values.clone();
    let mut edits = shared::show(ui, &v, CAPS, true, &|s| tl!(s).to_string(), &mut host);
    edits.append(&mut host.edits);
    let sh = host.sh;
    for edit in edits {
        apply(app, ui, &sh, &v, edit);
    }
}
