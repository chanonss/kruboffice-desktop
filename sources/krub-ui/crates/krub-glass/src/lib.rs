//! The glass the KrubOffice applications' ribbon and floating side panels are made of: what lies
//! under it, blurred, with a tint over it. One recipe for every surface and every app.
//!
//! How it works: an app draws its document as always, on egui's background layer. At the end of
//! the pass [`Glass::finish`] takes the shapes lying under the glass surfaces, and the graphics
//! card draws them a second time, small, into a picture of its own, blurs that once, and each
//! surface shows its part of it. So it blurs whatever the app drew (pages, pictures, cells,
//! highlights) at any zoom, only for the area on screen, and an app needs no pictures of its
//! pages for it.
//!
//! Where there is no graphics card to do this, or it is too slow, the surfaces are plain tints
//! that let very little through ([`Mode::Tint`]).
//!
//! Nothing here panics, and there is no `unsafe`.

mod animations;
mod float;
mod gpu;
mod pace;
mod recipe;
mod room;
mod setting;
mod slide;
mod window;

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use egui::{Color32, Context, CornerRadius, LayerId, Rect, Shape, Stroke, StrokeKind, Ui, vec2};

pub use animations::Animations;
pub use float::{Place, Sides, Spec, is_panel_point, keep_windows_above, pane_id, pane_rect};
pub use pace::Pace;
pub use recipe::{contrast, fallback_alpha, over, tint, tint_alpha};
pub use room::{MakeRoom, SLACK};
pub use setting::{DEFAULT, Setting, WIDTH as SETTING_WIDTH, settle};
pub use slide::{SLIDE_SECS, Slide, ease_out, slide};
pub use window::{HEADER_H, MAX_BODY, WINDOW_RADIUS, Window, header_line};

/// The gap around a floating panel, and from the window's edge to the ribbon's first capsule.
pub const GAP: f32 = 8.0;
/// A floating panel's corner radius.
pub const RADIUS: f32 = 16.0;
/// The blur's reach (one standard deviation), in points.
pub const BLUR: f32 = 24.0;
/// How much stronger the colours are seen through the glass.
pub const SATURATION: f32 = 1.7;

/// How the glass is made in this pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The content under it, blurred, with the tint over it.
    Blur,
    /// The tint alone, nearly solid: no graphics card for the blur, or it is too slow.
    Tint,
    /// The setting is at 100%.
    Solid,
}

#[derive(Default)]
struct Inner {
    /// The surfaces drawn in this pass.
    regions: Vec<Rect>,
    /// Where this pass's picture of the content goes, for the surfaces already drawn.
    slot: Arc<OnceLock<gpu::Content>>,
    passes: u64,
    changed: bool,
    pace: Pace,
    last_time: f64,
    steady: bool,
}

/// The glass of one window. Cheap to clone; an app keeps one.
#[derive(Clone, Default)]
pub struct Glass {
    render_state: Option<egui_wgpu::RenderState>,
    inner: Arc<Mutex<Inner>>,
}

/// The hairline around a face and the light along its upper edge.
fn edges(rect: Rect, radius: f32, dark: bool) -> [Shape; 2] {
    let edge = if dark { Color32::from_white_alpha(34) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 30) };
    let light = if dark { Color32::from_white_alpha(46) } else { Color32::from_white_alpha(230) };
    let (x0, x1, y) = (rect.min.x + radius, rect.max.x - radius, rect.min.y + 1.5);
    [
        Shape::rect_stroke(rect, corner(radius), Stroke::new(1.0, edge), StrokeKind::Inside),
        Shape::line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], Stroke::new(1.0, light)),
    ]
}

impl Glass {
    /// Glass drawn by the window's graphics card. Without one, or with one that is only software,
    /// it is a plain tint.
    pub fn new(render_state: Option<egui_wgpu::RenderState>) -> Glass {
        let hardware = render_state.filter(|rs| rs.adapter.get_info().device_type != egui_wgpu::wgpu::DeviceType::Cpu);
        if let Some(rs) = &hardware {
            gpu::install(rs);
        }
        Glass { render_state: hardware, inner: Arc::default() }
    }

    /// Like [`Glass::new`], also blurring in software: for screenshots and tests.
    pub fn even_in_software(render_state: egui_wgpu::RenderState) -> Glass {
        gpu::install(&render_state);
        Glass { render_state: Some(render_state), inner: Arc::default() }
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Start a pass: call before the first surface is drawn. `opacity` is the setting, 0 to 1.
    pub fn begin(&self, ctx: &Context, opacity: f32) {
        let (now, dt) = ctx.input(|i| (i.time, i.unstable_dt));
        let mut inner = self.inner();
        inner.regions.clear();
        inner.slot = Arc::default();
        inner.passes = inner.passes.wrapping_add(1);
        // Only a frame that follows on another at once says how fast frames can come.
        if self.render_state.is_some() && opacity < 1.0 && inner.steady && now > inner.last_time {
            inner.pace.frame(dt);
        }
        inner.last_time = now;
        inner.steady = false;
    }

    /// How the surfaces are made at `opacity`.
    pub fn mode(&self, opacity: f32) -> Mode {
        if recipe::sane(opacity) >= 1.0 {
            Mode::Solid
        } else if self.render_state.is_some() && self.inner().pace.blur() {
            Mode::Blur
        } else {
            Mode::Tint
        }
    }

    /// The app changed a picture the content shows (a page drawn again, say). The blur sees a new
    /// picture one frame later, so it asks for that frame.
    pub fn content_changed(&self) {
        self.inner().changed = true;
    }

    /// One glass surface over `rect`, its corners rounded by `radius`: only the material, no edge.
    pub fn surface(&self, painter: &egui::Painter, rect: Rect, radius: f32, dark: bool, opacity: f32) {
        painter.add(self.surface_shape(rect, radius, dark, opacity));
    }

    fn surface_shape(&self, rect: Rect, radius: f32, dark: bool, opacity: f32) -> Shape {
        if !rect.is_positive() {
            return Shape::Noop;
        }
        let tint = recipe::tint(dark);
        match self.mode(opacity) {
            Mode::Blur => {
                let (slot, index) = {
                    let mut inner = self.inner();
                    inner.regions.push(rect);
                    (Arc::clone(&inner.slot), inner.regions.len() - 1)
                };
                let surface = gpu::Surface { slot, index, rect, radius, tint, alpha: recipe::tint_alpha(dark, opacity) };
                egui_wgpu::Callback::new_paint_callback(rect, surface).into()
            }
            Mode::Tint => Shape::rect_filled(rect, corner(radius), alpha(tint, recipe::fallback_alpha(opacity))),
            Mode::Solid => Shape::rect_filled(rect, corner(radius), tint),
        }
    }

    /// A floating panel's face: a soft shadow, the glass, a hairline round it and a thin light
    /// along its top. The shadow falls no higher than `shadow_top` (the ribbon's lower edge).
    pub fn panel(&self, ui: &Ui, rect: Rect, dark: bool, opacity: f32, shadow_top: f32) {
        let shadow = egui::Shadow { offset: [0, 4], blur: 20, spread: 0, color: Color32::from_black_alpha(if dark { 110 } else { 38 }) };
        self.face(ui, rect, RADIUS, dark, opacity, &[shadow], shadow_top);
    }

    /// A floating window's face, lifted higher off the document than a panel ([`Glass::window`]).
    pub fn sheet(&self, ui: &Ui, rect: Rect, dark: bool, opacity: f32) {
        self.face(ui, rect, WINDOW_RADIUS, dark, opacity, &Self::sheet_shadows(dark), f32::NEG_INFINITY);
    }

    /// The same face as shapes, for a window whose own code puts them under what is in it.
    pub fn sheet_shapes(&self, rect: Rect, dark: bool, opacity: f32) -> Vec<Shape> {
        let mut shapes: Vec<Shape> = Self::sheet_shadows(dark).iter().map(|s| s.as_shape(rect, corner(WINDOW_RADIUS)).into()).collect();
        shapes.push(self.surface_shape(rect, WINDOW_RADIUS, dark, opacity));
        shapes.extend(edges(rect, WINDOW_RADIUS, dark));
        shapes
    }

    fn sheet_shadows(dark: bool) -> [egui::Shadow; 2] {
        let ink = |light: u8, night: u8| Color32::from_black_alpha(if dark { night } else { light });
        let near = egui::Shadow { offset: [0, 3], blur: 10, spread: 0, color: ink(30, 90) };
        let far = egui::Shadow { offset: [0, 18], blur: 50, spread: 0, color: ink(82, 150) };
        [far, near]
    }

    #[allow(clippy::too_many_arguments)] // a rectangle, its look and its shadows
    fn face(&self, ui: &Ui, rect: Rect, radius: f32, dark: bool, opacity: f32, shadows: &[egui::Shadow], shadow_top: f32) {
        let mut room = rect.expand(80.0);
        room.min.y = room.min.y.max(shadow_top);
        let under = ui.painter().with_clip_rect(room);
        for shadow in shadows {
            under.add(shadow.as_shape(rect, corner(radius)));
        }
        let painter = ui.painter().with_clip_rect(rect.expand(1.0));
        self.surface(&painter, rect, radius, dark, opacity);
        painter.extend(edges(rect, radius, dark));
    }

    /// End the pass: take what `layer` shows under this pass's surfaces, for the blur. Call after
    /// the document and every surface are drawn. `back` is the colour where nothing is drawn.
    pub fn finish(&self, ctx: &Context, layer: LayerId, back: Color32) {
        let Some(rs) = &self.render_state else { return };
        let (regions, slot, changed, id) = {
            let mut inner = self.inner();
            // The next frame comes at once if one was asked for by now.
            inner.steady = ctx.has_requested_repaint();
            (inner.regions.clone(), Arc::clone(&inner.slot), std::mem::take(&mut inner.changed), inner.passes)
        };
        if regions.is_empty() {
            return;
        }
        // The blur gathers from about three times its reach around each surface.
        let near: Vec<Rect> = regions.iter().map(|r| r.expand(3.0 * BLUR)).collect();
        let shapes: Vec<egui::epaint::ClippedShape> = ctx.graphics(|g| {
            g.get(layer).map_or_else(Vec::new, |list| {
                list.all_entries()
                    .filter(|s| !matches!(s.shape, Shape::Noop | Shape::Callback(_)))
                    .filter(|s| {
                        let seen = s.shape.visual_bounding_rect().intersect(s.clip_rect);
                        seen.is_positive() && near.iter().any(|r| r.intersects(seen))
                    })
                    .cloned()
                    .collect()
            })
        });
        let meshes = ctx.tessellate(shapes, ctx.pixels_per_point());
        let (textures, missing) = gpu::textures(rs, &meshes);
        if missing || changed {
            // A picture made in this pass reaches the graphics card with this frame, too late for
            // its blur: draw once more.
            ctx.request_repaint();
        }
        let content = gpu::Content::new(id, ctx.content_rect().size(), back, meshes, textures);
        let _ = slot.set(content);
    }
}

fn corner(radius: f32) -> CornerRadius {
    CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8)
}

fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Where a floating panel of `width` lies in `room` (the canvas below the ribbon and above the
/// status bar): [`GAP`] from the outer edge, the top and the bottom, and slid out past that edge as
/// `shown` goes from 1 to 0. `beside` is how far another panel on that side takes its place at the
/// edge, 0 to 1 (that one may be sliding itself).
pub fn panel_rect(room: Rect, right: bool, width: f32, beside: f32, shown: f32) -> Rect {
    let step = (width + GAP) * beside.clamp(0.0, 1.0);
    let out = (1.0 - shown.clamp(0.0, 1.0)) * (width + GAP);
    let x = if right { room.max.x - GAP - width - step + out } else { room.min.x + GAP + step - out };
    let height = (room.height() - 2.0 * GAP).max(0.0);
    Rect::from_min_size(egui::pos2(x, room.min.y + GAP), vec2(width, height))
}

#[cfg(test)]
mod tests;
