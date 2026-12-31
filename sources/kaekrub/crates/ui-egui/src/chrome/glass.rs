//! KaeKrub: the see-through glass the top bar, the ribbon and the side panels are made of (`krub-glass`, the same in
//! every KrubOffice app). Each bar and panel is a layer of its own over the document, so the page can run on beneath it
//! and no click or wheel turn on it reaches the page.

use craft::ui::contract::overlay::on_own_layer;
use egui::{Area, Color32, Context, Id, LayerId, Order, Rect, Ui, UiBuilder};
use krub_glass::{Glass, keep_windows_above, pane_id};

use crate::PdfCraftApp;

/// The layers of the glass, by the names their panels and bars are placed under.
pub(crate) const TITLE: &str = "kaekrub-title";
pub(crate) const RIBBON: &str = "kaekrub-ribbon-bar";
pub(crate) const NAVIGATION: &str = "kaekrub-navigation";
pub(crate) const TOOLS: &str = "kaekrub-tools";

/// A theme colour as egui paints it.
pub(crate) fn token(c: craft::theme::Rgba) -> Color32 {
    let [r, g, b, a] = c.0;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

impl PdfCraftApp {
    /// Draws the glass with the window's graphics card, `state`; without one it is a plain tint.
    pub fn use_glass(&mut self, state: Option<eframe::egui_wgpu::RenderState>) {
        self.glass = Glass::new(state);
    }

    /// The same blur in software, for screenshots.
    pub fn use_software_glass(&mut self, state: eframe::egui_wgpu::RenderState) {
        self.glass = Glass::even_in_software(state);
    }
}

/// Starts the glass of a pass, before the first bar.
pub(crate) fn begin(app: &PdfCraftApp, ctx: &Context) {
    // The headings of the panels KrubOffice's apps share are in each app's own colour.
    krub_icons::kit::set_heading(ctx, crate::chrome::ribbon::CINNABAR_INK);
    app.glass.begin(ctx, app.glass_opacity);
    // Every dialog lies on the sheet the settings lie on.
    let (glass, opacity, dark) = (app.glass.clone(), app.glass_opacity, ctx.global_style().visuals.dark_mode);
    craft::ui::dialog::set_dialog_sheet(ctx, Some(std::sync::Arc::new(move |rect| glass.sheet_shapes(rect, dark, opacity))));
}

/// Ends it, once the document, every bar, panel and dialog are drawn: what they blur is what the window's own layer shows.
pub(crate) fn finish(app: &PdfCraftApp, ui: &Ui) {
    let back = token(craft::ui::runtime::env::Env::of(ui).tokens.color.surface.canvas);
    app.glass.finish(ui.ctx(), LayerId::background(), back);
}

/// Keeps the windows above the bars and panels, whose layers a press brings to the front.
pub(crate) fn keep_below(ui: &Ui) {
    let chrome: Vec<Id> = [TITLE, RIBBON, NAVIGATION, TOOLS].into_iter().map(pane_id).collect();
    keep_windows_above(ui.ctx(), &chrome);
}

/// Draws a bar at `rect`, `name` its layer, on a layer of glass over the document. `ui` is the bar's place in the window.
pub(crate) fn bar(app: &mut PdfCraftApp, ui: &Ui, name: &'static str, rect: Rect, add: impl FnOnce(&mut PdfCraftApp, &mut Ui)) {
    // A measuring run draws nothing on a layer: it would stand there beside the real one.
    if ui.is_sizing_pass() || !rect.is_positive() {
        return;
    }
    let (glass, opacity) = (app.glass.clone(), app.glass_opacity);
    let dark = ui.visuals().dark_mode;
    // The layer senses no click of its own: what lies on it, a disabled button too, keeps its hover.
    Area::new(pane_id(name))
        .order(Order::Middle)
        .sense(egui::Sense::hover())
        .fixed_pos(rect.min)
        .default_size(rect.size())
        .movable(false)
        .constrain(false)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            ui.set_clip_rect(rect);
            ui.expand_to_include_rect(rect);
            glass.surface(ui.painter(), rect, 0.0, dark, opacity);
            let ctx = ui.ctx().clone();
            on_own_layer(&ctx, || add(app, &mut ui.new_child(UiBuilder::new().max_rect(rect))));
        });
}
