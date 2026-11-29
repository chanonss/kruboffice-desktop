//! Floating objects on the sheet: charts (rendered by `gridcraft-chart` into primitives that
//! we paint with egui), pictures, shapes, equations, slicers and form controls (`form_controls.rs`).

use std::sync::Arc;

use egui::epaint::{PathShape, PathStroke};
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use gridcraft_chart::{HAlign, Prim, VAlign};
use gridcraft_engine::model::{Anchor, ObjKind, ObjRef, ShapeKind, Sheet, Workbook};

use crate::SheetApp;
use crate::grid::Geo;
use crate::theme::{self, Tokens};

fn rgba(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

struct EguiMeasure<'a> {
    painter: &'a Painter,
    z: f32,
}

impl gridcraft_chart::Measure for EguiMeasure<'_> {
    fn text_width(&self, text: &str, size: f32, bold: bool) -> f32 {
        let font = if bold { theme::ui_bold(size * self.z) } else { theme::ui_font(size * self.z) };
        self.painter.layout_no_wrap(text.to_string(), font, Color32::BLACK).size().x / self.z.max(0.01)
    }
}

/// Paints `chart` (not necessarily on the sheet: the Recommended Charts preview) scaled to fit
/// `rect`.
pub fn paint_chart(p: &Painter, rect: Rect, wb: &Workbook, sheet: usize, chart: &gridcraft_engine::model::Chart) {
    let (w, h) = (chart.anchor.width.max(1.0), chart.anchor.height.max(1.0));
    let z = (rect.width() / w).min(rect.height() / h);
    if !(z.is_finite() && z > 0.0) {
        return;
    }
    let origin = rect.center() - vec2(w * z, h * z) / 2.0;
    let data = gridcraft_chart::resolve(wb, sheet, chart);
    let m = EguiMeasure { painter: p, z };
    let prims = gridcraft_chart::render(chart, &data, w, h, &m);
    paint_prims(&p.with_clip_rect(rect.intersect(p.clip_rect())), origin, &prims, z);
}

/// Paints chart primitives at `origin`, scaled by `z`.
pub fn paint_prims(p: &Painter, origin: Pos2, prims: &[Prim], z: f32) {
    let pt = |x: f32, y: f32| pos2(origin.x + x * z, origin.y + y * z);
    for prim in prims {
        match prim {
            Prim::Rect { x, y, w, h, fill, stroke, radius } => {
                let r = Rect::from_min_size(pt(*x, *y), vec2(w * z, h * z));
                if let Some(f) = fill {
                    p.rect_filled(r, radius * z, rgba(*f));
                }
                if let Some((c, wd)) = stroke {
                    p.rect_stroke(r, radius * z, Stroke::new(wd * z.max(0.5), rgba(*c)), StrokeKind::Inside);
                }
            }
            Prim::Line { pts, color, width, dash } => {
                let v: Vec<Pos2> = pts.iter().map(|q| pt(q[0], q[1])).collect();
                if v.len() < 2 {
                    continue;
                }
                if *dash {
                    p.extend(egui::Shape::dashed_line(&v, Stroke::new(width * z.max(0.5), rgba(*color)), 4.0 * z, 3.0 * z));
                } else {
                    p.add(PathShape::line(v, PathStroke::new(width * z.max(0.5), rgba(*color))));
                }
            }
            Prim::Polygon { pts, fill, stroke } => {
                let v: Vec<Pos2> = pts.iter().map(|q| pt(q[0], q[1])).collect();
                if v.len() < 3 {
                    continue;
                }
                // Polygons may be concave (areas): triangulate as a fan from the first point
                // when convex, else draw through a mesh of the closed path.
                let shape = PathShape { points: v.clone(), closed: true, fill: rgba(*fill), stroke: PathStroke::NONE };
                if is_convex(&v) {
                    p.add(shape);
                } else {
                    p.add(egui::Shape::mesh(area_mesh(&v, rgba(*fill))));
                }
                if let Some((c, w)) = stroke {
                    p.add(PathShape::closed_line(v, PathStroke::new(w * z.max(0.5), rgba(*c))));
                }
            }
            Prim::Wedge { cx, cy, r_outer, r_inner, a0, a1, fill, stroke } => {
                let c = pt(*cx, *cy);
                let steps = (((a1 - a0).abs() / 0.05).ceil() as usize).clamp(2, 400);
                let at = |a: f32, r: f32| pos2(c.x + r * z * a.sin(), c.y - r * z * a.cos());
                let mut mesh = egui::Mesh::default();
                let col = rgba(*fill);
                for i in 0..=steps {
                    let a = a0 + (a1 - a0) * i as f32 / steps as f32;
                    mesh.colored_vertex(at(a, *r_outer), col);
                    mesh.colored_vertex(if *r_inner > 0.0 { at(a, *r_inner) } else { c }, col);
                }
                for i in 0..steps as u32 {
                    let b = i * 2;
                    mesh.add_triangle(b, b + 1, b + 2);
                    mesh.add_triangle(b + 1, b + 3, b + 2);
                }
                p.add(egui::Shape::mesh(mesh));
                if let Some((sc, w)) = stroke {
                    let mut outline: Vec<Pos2> = (0..=steps).map(|i| at(a0 + (a1 - a0) * i as f32 / steps as f32, *r_outer)).collect();
                    if *r_inner > 0.0 {
                        outline.extend((0..=steps).rev().map(|i| at(a0 + (a1 - a0) * i as f32 / steps as f32, *r_inner)));
                    } else {
                        outline.push(c);
                    }
                    p.add(PathShape::closed_line(outline, PathStroke::new(w * z.max(0.5), rgba(*sc))));
                }
            }
            Prim::Circle { cx, cy, r, fill, stroke } => {
                if let Some(f) = fill {
                    p.circle_filled(pt(*cx, *cy), r * z, rgba(*f));
                }
                if let Some((c, w)) = stroke {
                    p.circle_stroke(pt(*cx, *cy), r * z, Stroke::new(w * z.max(0.5), rgba(*c)));
                }
            }
            Prim::Text { x, y, text, size, color, bold, align, valign, rotation } => {
                let font: FontId = if *bold { theme::ui_bold(size * z) } else { theme::ui_font(size * z) };
                let galley = p.layout_no_wrap(text.clone(), font, rgba(*color));
                let sz = galley.size();
                let ax = match align {
                    HAlign::Left => 0.0,
                    HAlign::Center => 0.5,
                    HAlign::Right => 1.0,
                };
                let ay = match valign {
                    VAlign::Top => 0.0,
                    VAlign::Middle => 0.5,
                    VAlign::Bottom => 1.0,
                };
                let anchor = pt(*x, *y);
                if *rotation == 0.0 {
                    p.galley(pos2(anchor.x - sz.x * ax, anchor.y - sz.y * ay), galley, rgba(*color));
                } else {
                    // Rotate about the anchor: offset the galley origin by the rotated alignment.
                    let (s, c) = rotation.sin_cos();
                    let off = vec2(-sz.x * ax, -sz.y * ay);
                    let rot = vec2(off.x * c - off.y * s, off.x * s + off.y * c);
                    let mut shape = egui::epaint::TextShape::new(anchor + rot, galley, rgba(*color));
                    shape.angle = *rotation;
                    p.add(shape);
                }
            }
        }
    }
}

fn is_convex(v: &[Pos2]) -> bool {
    let n = v.len();
    let mut sign = 0.0f32;
    for i in 0..n {
        let a = v[i];
        let b = v[(i + 1) % n];
        let c = v[(i + 2) % n];
        let cross = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        if cross.abs() > 1e-3 {
            if sign == 0.0 {
                sign = cross.signum();
            } else if cross.signum() != sign {
                return false;
            }
        }
    }
    true
}

/// Area charts produce "mountain" polygons whose bottom edge is a straight baseline: fill them
/// as vertical strips (exact for such shapes, acceptable for others).
fn area_mesh(v: &[Pos2], col: Color32) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    let n = v.len();
    if n < 3 {
        return mesh;
    }
    let half = n / 2;
    for i in 0..half.saturating_sub(1) {
        let a = v[i];
        let b = v[i + 1];
        let c = v[n - 2 - i];
        let d = v[n - 1 - i];
        let base = mesh.vertices.len() as u32;
        for q in [a, b, c, d] {
            mesh.colored_vertex(q, col);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    mesh
}

/// The size (screen points at zoom `z`) and face of a shape's text: its own, else 11 pt in the
/// workbook's body font, as Excel, print and the PDF show it. The in-place editor uses it too, so
/// typing looks like the result.
pub(crate) fn shape_text_font(wb: &Workbook, sp: &gridcraft_engine::model::Shape, z: f32) -> (f32, egui::FontFamily) {
    let f = &sp.format;
    let pt = f.font_size.unwrap_or(gridcraft_engine::model::ShapeKind::DEFAULT_TEXT_SIZE);
    let size = (pt * 96.0 / 72.0).clamp(1.0, 2000.0) * z;
    (size, theme::cell_family(f.font.as_deref().unwrap_or(&wb.theme.minor_font), f.bold, f.italic))
}

/// The colour of a shape's text: its own, else black in text boxes and WordArt and white in
/// other shapes.
pub(crate) fn shape_text_color(wb: &Workbook, sp: &gridcraft_engine::model::Shape) -> Color32 {
    let default_color = if matches!(sp.kind, ShapeKind::TextBox | ShapeKind::WordArt) { Color32::BLACK } else { Color32::WHITE };
    sp.format.text_color.and_then(|c| c.resolve(&wb.theme)).map(theme::color32).unwrap_or(default_color)
}

/// A shape's text with its formatting: size, bold/italic, typeface, colour, outline, horizontal
/// alignment and vertical anchor. Shapes other than text boxes default to white text centred in
/// the shape; text boxes to black text at the top left.
fn paint_shape_text(p: &Painter, wb: &Workbook, sp: &gridcraft_engine::model::Shape, r: Rect, z: f32) {
    use gridcraft_engine::model::{ShapeTextAlign, ShapeTextAnchor};
    let f = &sp.format;
    let text_box = sp.kind == ShapeKind::TextBox;
    let align = f.align.unwrap_or(if text_box { ShapeTextAlign::Left } else { ShapeTextAlign::Center });
    let anchor = f.anchor.unwrap_or(if text_box { ShapeTextAnchor::Top } else { ShapeTextAnchor::Middle });
    let color = shape_text_color(wb, sp);
    let (size, family) = shape_text_font(wb, sp, z);
    let inset = 4.0;
    let width = (r.width() - 2.0 * inset).max(1.0);
    let mut job = egui::text::LayoutJob::simple(sp.text.clone(), FontId::new(size, family), color, width);
    job.halign = match align {
        ShapeTextAlign::Left => egui::Align::LEFT,
        ShapeTextAlign::Center => egui::Align::Center,
        ShapeTextAlign::Right => egui::Align::RIGHT,
    };
    let g = p.layout_job(job);
    let x = match align {
        ShapeTextAlign::Left => r.left() + inset,
        ShapeTextAlign::Center => r.center().x,
        ShapeTextAlign::Right => r.right() - inset,
    };
    let y = match anchor {
        ShapeTextAnchor::Top => r.top() + inset,
        ShapeTextAnchor::Middle => r.center().y - g.size().y / 2.0,
        ShapeTextAnchor::Bottom => r.bottom() - inset - g.size().y,
    };
    let pos = pos2(x, y);
    let clip = p.with_clip_rect(r.intersect(p.clip_rect()));
    // WordArt's drop shadow: the text again, offset down and right, under everything else.
    if let Some(sc) = f.text_shadow.and_then(|c| c.resolve(&wb.theme)).map(theme::color32) {
        let d = (size * 0.05).clamp(1.0, 24.0);
        clip.galley_with_override_text_color(pos + vec2(d, d), g.clone(), sc);
    }
    // egui has no stroked text: the outline is the text drawn in the outline colour, offset in
    // eight directions by the outline width, under the filled text.
    if let Some((c, w)) = f.text_outline
        && let Some(oc) = c.resolve(&wb.theme).map(theme::color32)
    {
        let d = (w * 96.0 / 72.0 * z / 2.0).clamp(0.5, 20.0);
        for (dx, dy) in [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (0.0, 1.0), (1.0, 1.0)] {
            clip.galley_with_override_text_color(pos + vec2(dx * d, dy * d), g.clone(), oc);
        }
    }
    clip.galley(pos, g, color);
}

/// Resolves and renders `ch` (chart `ci` of sheet `si`), at zoom `z`.
fn render_chart(p: &Painter, z: f32, wb: &Workbook, si: usize, ch: &gridcraft_engine::model::Chart) -> Vec<Prim> {
    #[cfg(test)]
    tests::RENDERS.with(|c| c.set(c.get() + 1));
    let data = gridcraft_chart::resolve(wb, si, ch);
    let m = EguiMeasure { painter: p, z };
    gridcraft_chart::render(ch, &data, ch.anchor.width, ch.anchor.height, &m)
}

/// The primitives of chart `ci` of sheet `si`: from the frame cache when the workbook, zoom and
/// screen scale are those it was rendered for, else rendered now (see [`crate::chartcache`]).
fn chart_prims(app: &SheetApp, p: &Painter, z: f32, wb: &Arc<Workbook>, si: usize, ci: usize, ch: &gridcraft_engine::model::Chart) -> Arc<[Prim]> {
    // Only the active document's own workbook is cached: anything else cannot be tied to a uid.
    let Some(d) = app.session.active().filter(|d| Arc::ptr_eq(&d.wb, wb)) else {
        return render_chart(p, z, wb, si, ch).into();
    };
    // A series that calls NOW or RAND, directly or through a defined name, must be evaluated
    // again on every paint.
    if gridcraft_chart::has_volatile_series(wb, si, ch) {
        return render_chart(p, z, wb, si, ch).into();
    }
    let mut cache = app.chart_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    cache.get(d.uid, wb, si, ci, (z, p.ctx().pixels_per_point()), || render_chart(p, z, wb, si, ch))
}

pub(crate) fn anchor_rect(geo: &Geo, sh: &Sheet, a: &Anchor) -> Rect {
    let x = geo.x(sh, a.cell.col) + a.dx * geo.z;
    let y = geo.y(sh, a.cell.row) + a.dy * geo.z;
    Rect::from_min_size(pos2(x, y), vec2(a.width * geo.z, a.height.max(1.0) * geo.z))
}

/// The shapes one floating object painted (indices into the painter's layer) and its logical
/// rectangle, so a right-to-left sheet can move it as a whole instead of mirroring it.
pub(crate) struct PaintedObject {
    pub shapes: std::ops::Range<usize>,
    pub rect: Rect,
}

/// Ctrl+6 (Options › Advanced › "For objects, show: Nothing"): objects are neither drawn nor
/// clickable. Placeholders, which Excel no longer offers, show the objects.
pub(crate) fn objects_hidden(wb: &Workbook) -> bool {
    wb.show_objects == gridcraft_engine::model::ShowObjects::None
}

/// The selected chart's source outlines: its data as blocks with corner handles (#4389), or,
/// when its series are not one block, each series' values on this sheet.
fn paint_chart_outlines(app: &SheetApp, p: &Painter, geo: &Geo, wb: &Arc<Workbook>, si: usize, sh: &Sheet) {
    if let Some((_, data)) = selected_chart_data(app, geo, wb, si, sh, p.clip_rect()) {
        paint_chart_data(p, geo, sh, &data);
    } else if let Some(ch) = sh.charts.iter().find(|ch| app.selected_chart() == Some(ch.id))
        && anchor_rect(geo, sh, &ch.anchor).intersects(p.clip_rect())
    {
        // Series that are not one block of cells: each series' values on this sheet.
        for s in &ch.series {
            if let Ok(gridcraft_engine::formula::Expr::Ref(rf)) = gridcraft_engine::formula::parse(&s.values)
                && rf.sheet_name().is_none_or(|n| n.eq_ignore_ascii_case(&sh.name))
            {
                let rr = geo.range_rect(sh, rf.range());
                let color = Tokens::get(p.ctx()).ref_color(0, true);
                for pane in geo.range_panes(rf.range()) {
                    let pp = p.with_clip_rect(pane.intersect(p.clip_rect()));
                    pp.rect_stroke(rr, 0.0, Stroke::new(1.5, color), StrokeKind::Inside);
                }
            }
        }
    }
}

pub(crate) fn paint_objects(app: &SheetApp, p: &Painter, geo: &Geo, wb: &Arc<Workbook>, si: usize, sh: &Sheet) -> Vec<PaintedObject> {
    let mut painted = Vec::new();
    if objects_hidden(wb) {
        return painted;
    }
    // Source outlines stay in cell space beneath every floating object.
    paint_chart_outlines(app, p, geo, wb, si, sh);
    let mut done = |start: egui::layers::ShapeIdx, rect: Rect| painted.push(PaintedObject { shapes: start.0..p.add(egui::Shape::Noop).0, rect });
    // The grid paints the active workbook: its pictures are cached under it.
    let doc = app.session.active().map_or(0, |d| d.uid);
    // In the sheet's stacking order, lowest first (Arrange › Bring to Front…).
    for (o, at) in sh.stacking_indexed() {
        match o.kind {
            ObjKind::Shape | ObjKind::Equation => {
                let Some(sp) = sh.shapes.get(at) else { continue };
                let r = anchor_rect(geo, sh, &sp.anchor);
                if !r.intersects(p.clip_rect()) {
                    continue;
                }
                let start = p.add(egui::Shape::Noop);
                paint_shape(p, wb, sp, r, geo.z, !app.editing_text_box(sp.id));
                done(start, r);
            }
            ObjKind::Image => {
                let Some(im) = sh.images.get(at) else { continue };
                let r = anchor_rect(geo, sh, &im.anchor);
                if !r.intersects(p.clip_rect()) {
                    continue;
                }
                let start = p.add(egui::Shape::Noop);
                if let Some(tex) = crate::floating_pictures::texture(p.ctx(), doc, im, r) {
                    p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                } else {
                    p.rect_filled(r, 0.0, Tokens::get(p.ctx()).sheet_track);
                }
                done(start, r);
            }
            ObjKind::Chart => {
                let (ci, Some(ch)) = (at, sh.charts.get(at)) else { continue };
                let r = anchor_rect(geo, sh, &ch.anchor);
                if !r.intersects(p.clip_rect()) {
                    continue;
                }
                let start = p.add(egui::Shape::Noop);
                // Soft shadow + white card.
                p.rect_filled(r.translate(vec2(0.0, 1.5)), 2.0, Color32::from_black_alpha(18));
                p.rect_filled(r, 0.0, Tokens::get(p.ctx()).grid_bg);
                let prims = chart_prims(app, p, geo.z, wb, si, ci, ch);
                paint_prims(&p.with_clip_rect(r.intersect(p.clip_rect())), r.min, &prims, geo.z);
                done(start, r);
            }
            ObjKind::Slicer => {
                if let Some(sl) = sh.slicers.get(at) {
                    paint_slicer(p, geo, wb, si, sh, sl);
                }
            }
            ObjKind::Control => {}
        }
    }
    // Form controls sit above every other object.
    let hover = p.ctx().input(|i| i.pointer.hover_pos()).map(|h| geo.mirror_pos(h)).filter(|h| geo.in_cells(*h));
    for c in &sh.controls {
        let r = anchor_rect(geo, sh, &c.anchor);
        // A slider's value shows beside it while it is dragged.
        if !r.expand(24.0).intersects(p.clip_rect()) {
            continue;
        }
        let start = p.add(egui::Shape::Noop);
        crate::form_controls::paint(p, r, c, geo.z, crate::form_controls::look(app, geo, c, r, hover));
        done(start, r);
    }
    // The selected object's frame and handles go over every object, and move with it on a
    // right-to-left sheet.
    if let Some((start, r)) = paint_selection_frame(app, p, geo, sh) {
        done(start, r);
    }
    // The faint padlock on a locked object under the pointer (owner, 2026-11-23).
    if let Some(h) = hover
        && let Some((o, r)) = hit(app, geo, sh, h)
        && app.selected_object != Some(o)
        && sh.object_anchor(o).is_some_and(|a| a.locked)
    {
        krub_icons::object_lock::paint_hover(p, corners(r, frame_of(sh, o).0));
    }
    krub_icons::object_lock::show_note(p.ctx(), crate::i18n::current(p.ctx()).tr("Locked. Unlock it from the right-click menu."));
    painted
}

/// The four corners of `r` turned `deg` about its centre, clockwise from the top left.
fn corners(r: Rect, deg: f32) -> [egui::Pos2; 4] {
    [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|c| crate::frame::turn(c, r.center(), deg))
}

/// Paints shape `sp` in `r` at zoom `z` (sheet pixels to points): fill, outline, effects and,
/// when `show_text`, its text. The sheet and the Print page's preview both draw shapes with it.
pub(crate) fn paint_shape(p: &Painter, wb: &Workbook, sp: &gridcraft_engine::model::Shape, r: Rect, z: f32, show_text: bool) {
    let mut label = true;
    let f = &sp.format;
    // Transparency (percent) as the colour's alpha.
    let alpha = |c: Color32, t: f32| c.gamma_multiply((1.0 - t / 100.0).clamp(0.0, 1.0));
    let base_fill = if f.no_fill {
        Color32::TRANSPARENT
    } else {
        alpha(sp.fill.resolve(&wb.theme).map(theme::color32).unwrap_or(Color32::TRANSPARENT), f.fill_transparency)
    };
    // Soft edges fade the fill out towards the edge (painted in layers below), outline and all.
    let soft = f.soft_edge > 0.0
        && base_fill != Color32::TRANSPARENT
        && matches!(sp.kind, ShapeKind::Rectangle | ShapeKind::TextBox | ShapeKind::RoundedRectangle | ShapeKind::Ellipse | ShapeKind::Triangle);
    let fill = if soft { Color32::TRANSPARENT } else { base_fill };
    let line = if f.no_line || soft {
        Color32::TRANSPARENT
    } else {
        alpha(sp.line.resolve(&wb.theme).map(theme::color32).unwrap_or(Color32::DARK_GRAY), f.line_transparency)
    };
    // Outline width: points to sheet pixels (96 to the inch), at the zoom; 1 px by default.
    let lw = f.line_width.map_or(1.0, |w| w * 96.0 / 72.0 * z);
    let stroke = Stroke::new(lw, line);
    // Flips mirror about the box's centre, then the rotation turns it clockwise.
    let (c, (sin, cos)) = (r.center(), f.rotation.to_radians().sin_cos());
    let place = |q: Pos2| {
        let mut v = q - c;
        if f.flip_h {
            v.x = -v.x;
        }
        if f.flip_v {
            v.y = -v.y;
        }
        c + vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
    };
    let turned = f.rotation.rem_euclid(360.0) != 0.0;
    let dashed = f.line_dash != gridcraft_engine::model::LineDash::Solid;
    // An outline along `pts` (closed when `closed`), dashed when asked.
    let outline = |p: &Painter, pts: &[Pos2], closed: bool| {
        if line == Color32::TRANSPARENT || pts.len() < 2 {
            return;
        }
        let mut path = pts.to_vec();
        if closed {
            path.push(pts[0]);
        }
        if dashed {
            let (dash, gap) = dash_pattern(f.line_dash, lw.max(1.0));
            p.extend(egui::Shape::dashed_line(&path, stroke, dash, gap));
        } else {
            p.add(PathShape::line(path, PathStroke::new(lw, line)));
        }
    };
    let polygon = |p: &Painter, pts: Vec<Pos2>| {
        let pts: Vec<Pos2> = pts.into_iter().map(place).collect();
        p.add(PathShape::convex_polygon(pts.clone(), fill, Stroke::NONE));
        outline(p, &pts, true);
    };
    // Effects: the shadow and glow go under the shape, which covers their inner part.
    paint_effects(p, wb, sp, r, z, base_fill, lw, soft, &place);
    match sp.kind {
        ShapeKind::Rectangle | ShapeKind::TextBox if turned || dashed || f.line_width.is_some() => {
            polygon(p, vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]);
        }
        // WordArt is only its text (no fill or outline of its own).
        ShapeKind::WordArt => {}
        ShapeKind::Rectangle | ShapeKind::TextBox => {
            p.rect_filled(r, 0.0, fill);
            p.rect_stroke(r, 0.0, Stroke::new(1.0, line), StrokeKind::Inside);
        }
        ShapeKind::RoundedRectangle if turned || dashed || f.line_width.is_some() => {
            polygon(p, rounded_rect_points(r, corner_px(f, r)));
        }
        ShapeKind::RoundedRectangle => {
            p.rect_filled(r, corner_px(f, r), fill);
            p.rect_stroke(r, corner_px(f, r), Stroke::new(1.0, line), StrokeKind::Inside);
        }
        ShapeKind::Ellipse => {
            let pts: Vec<Pos2> = (0..64)
                .map(|i| {
                    let a = i as f32 / 64.0 * std::f32::consts::TAU;
                    pos2(r.center().x + r.width() / 2.0 * a.cos(), r.center().y + r.height() / 2.0 * a.sin())
                })
                .collect();
            polygon(p, pts);
        }
        ShapeKind::Triangle => {
            polygon(p, vec![pos2(r.center().x, r.top()), r.right_bottom(), r.left_bottom()]);
        }
        ShapeKind::Ink => {
            let pt = gridcraft_engine::cmd::draw::ink_width(sp);
            let w = pt * z;
            let pts: Vec<Pos2> = gridcraft_engine::cmd::draw::ink_points(sp).iter().map(|q| pos2(r.left() + q[0] * z, r.top() + q[1] * z)).collect();
            if pts.len() >= 2 {
                let col = ink_color(line, pt);
                p.add(PathShape::line(pts, PathStroke::new(w, col)));
            }
            label = false;
        }
        ShapeKind::Icon => {
            if let Some(icon) = crate::icons::from_name(&sp.text) {
                let t = Tokens::get(p.ctx());
                crate::icons::paint_on_sheet(p, r, icon, if fill == Color32::TRANSPARENT { t.cell_text } else { fill });
            }
            label = false;
        }
        ShapeKind::Equation => {
            crate::equation::paint_shape(p, r, sp, wb, z);
            label = false;
        }
        // Any other standard shape (owner, 2026-11-19): the shared library's outlines, filled
        // (concave ones too) and outlined like the others.
        ShapeKind::Preset(id) => paint_preset(p, id, r, fill, &place, &outline),
        ShapeKind::Line | ShapeKind::Arrow => {
            let (a, b) = (place(r.left_top()), place(r.right_bottom()));
            let w = f.line_width.map_or(2.0, |_| lw);
            if dashed {
                let (dash, gap) = dash_pattern(f.line_dash, w.max(1.0));
                p.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(w, line), dash, gap));
            } else {
                p.line_segment([a, b], Stroke::new(w, line));
            }
            // A head at the start and at the end; an Arrow shape has one at its end of its own.
            let head = |from: Pos2, tip: Pos2| {
                let d = (tip - from).normalized();
                let n = vec2(-d.y, d.x);
                let size = 10.0_f32.max(w * 3.0);
                p.add(PathShape::convex_polygon(vec![tip, tip - d * size + n * size / 2.0, tip - d * size - n * size / 2.0], line, Stroke::NONE));
            };
            if f.arrow_end || (sp.kind == ShapeKind::Arrow && !f.arrow_start) {
                head(a, b);
            }
            if f.arrow_start {
                head(b, a);
            }
        }
    }
    if label && show_text && !sp.text.is_empty() {
        paint_shape_text(p, wb, sp, r, z);
    }
}

/// Geometry of a slicer's parts within its screen rect.
pub struct SlicerLayout {
    pub header: Rect,
    /// Clear-filter button in the header.
    pub clear: Rect,
    /// One rect per value tile, in order.
    pub tiles: Vec<Rect>,
}

pub fn slicer_layout(rect: Rect, z: f32, n: usize, columns: u32) -> SlicerLayout {
    let header_h = 26.0 * z;
    let pad = 6.0 * z;
    let gap = 3.0 * z;
    let tile_h = 22.0 * z;
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), header_h));
    let cb = 16.0 * z;
    let clear = Rect::from_min_size(pos2(header.right() - pad - cb, header.top() + (header_h - cb) / 2.0), vec2(cb, cb));
    let cols = columns.max(1) as f32;
    let inner_left = rect.left() + pad;
    let inner_top = header.bottom() + pad;
    let inner_w = (rect.width() - 2.0 * pad).max(1.0);
    let tile_w = ((inner_w - (cols - 1.0) * gap) / cols).max(1.0);
    let mut tiles = Vec::with_capacity(n);
    for i in 0..n {
        let col = (i as f32) % cols;
        let row = (i as f32 / cols).floor();
        let x = inner_left + col * (tile_w + gap);
        let y = inner_top + row * (tile_h + gap);
        tiles.push(Rect::from_min_size(pos2(x, y), vec2(tile_w, tile_h)));
    }
    SlicerLayout { header, clear, tiles }
}

fn paint_slicer(p: &Painter, geo: &Geo, wb: &Workbook, si: usize, sh: &Sheet, sl: &gridcraft_engine::model::Slicer) {
    let tk = theme::Tokens::get(p.ctx());
    {
        let r = anchor_rect(geo, sh, &sl.anchor);
        if !r.intersects(p.clip_rect()) {
            return;
        }
        let items = gridcraft_engine::cmd::slicer::slicer_items(wb, si, sl);
        let lay = slicer_layout(r, geo.z, items.len(), sl.columns);
        let radius = 4.0 * geo.z;
        // Card + soft shadow.
        p.rect_filled(r.translate(vec2(0.0, 1.5)), radius, Color32::from_black_alpha(18));
        p.rect_filled(r, radius, tk.window);
        p.rect_stroke(r, radius, Stroke::new(1.0, tk.separator), StrokeKind::Inside);
        // Header.
        p.rect_filled(lay.header, radius, tk.accent_soft);
        p.rect_filled(Rect::from_min_max(pos2(lay.header.left(), lay.header.bottom() - radius), lay.header.max), 0.0, tk.accent_soft);
        let cap = if sl.caption.is_empty() { sl.column.clone() } else { sl.caption.clone() };
        p.text(lay.header.left_center() + vec2(8.0 * geo.z, 0.0), Align2::LEFT_CENTER, cap, theme::ui_bold(12.5 * geo.z), tk.accent_dark);
        // Clear-filter button (tinted when a filter is active).
        let filtered = sl.selected.is_some();
        if let Some(icon) = crate::icons::from_name("filter") {
            crate::icons::paint(p, lay.clear, icon, if filtered { tk.accent } else { tk.text_dim });
        }
        // Value tiles.
        for ((val, on), tr) in items.iter().zip(&lay.tiles) {
            if !r.contains(tr.left_top()) {
                continue; // overflowed the card; skip (no scroll yet)
            }
            let (fill, fg) = if *on { (tk.accent, tk.on_accent) } else { (tk.hover, tk.text_dim) };
            p.rect_filled(*tr, 3.0 * geo.z, fill);
            let cp = p.with_clip_rect(tr.intersect(p.clip_rect()));
            cp.text(tr.left_center() + vec2(6.0 * geo.z, 0.0), Align2::LEFT_CENTER, val, theme::ui_font(12.0 * geo.z), fg);
        }
    }
}

/// What a click inside a slicer hit.
pub enum SlicerAction {
    Toggle(String),
    Clear,
}

/// A click on a slicer's value tile or clear button, if any. A click elsewhere in a slicer returns
/// `None` so the caller can treat it as a select/drag on the object.
pub fn slicer_click(geo: &Geo, sh: &Sheet, wb: &Workbook, si: usize, p: Pos2) -> Option<(u32, SlicerAction)> {
    if !geo.cells.contains(p) || objects_hidden(wb) {
        return None;
    }
    for sl in sh.slicers.iter().rev() {
        let r = anchor_rect(geo, sh, &sl.anchor);
        if !r.contains(p) {
            continue;
        }
        let items = gridcraft_engine::cmd::slicer::slicer_items(wb, si, sl);
        let lay = slicer_layout(r, geo.z, items.len(), sl.columns);
        if lay.clear.contains(p) {
            return Some((sl.id, SlicerAction::Clear));
        }
        for ((val, _on), tr) in items.iter().zip(&lay.tiles) {
            if r.contains(tr.left_top()) && tr.contains(p) {
                return Some((sl.id, SlicerAction::Toggle(val.clone())));
            }
        }
        return None; // inside this (topmost) slicer, but on its header/background → select/drag
    }
    None
}

/// The selected object's frame, handles and (a shape's) rotation handle, when it shows: where
/// its painting starts and its rect.
fn paint_selection_frame(app: &SheetApp, p: &Painter, geo: &Geo, sh: &Sheet) -> Option<(egui::layers::ShapeIdx, Rect)> {
    let o = app.selected_object?;
    let r = object_rect(geo, sh, o).filter(|r| r.intersects(p.clip_rect()))?;
    let start = p.add(egui::Shape::Noop);
    let (deg, rotates, resizes) = frame_of(sh, o);
    if sh.object_anchor(o).is_some_and(|a| a.locked) {
        // Locked (owner, 2026-11-23): the shared look, a grey frame and a padlock, no handles.
        let c = corners(r, deg);
        if krub_icons::object_lock::take_ask() {
            krub_icons::object_lock::refuse(p.ctx(), krub_icons::object_lock::badge_rect(c).right_top());
        }
        krub_icons::object_lock::paint_selected(p.ctx(), p, c);
    } else {
        crate::frame::paint(p, r, deg, rotates, resizes);
        if let Some(at) = corner_handle_of(sh, o, r, deg).filter(|_| resizes) {
            crate::frame::paint_corner_handle(p, at);
            // While the handle is dragged, the radius as it changes, as the Shape pane's box
            // shows it (owner, 2026-11-24).
            if matches!(app.grid.drag, crate::grid::Drag::Corner { obj, .. } if obj == o)
                && let Some(s) = sh.shapes.iter().find(|s| s.id == o.id)
            {
                let (w, h) = (f64::from(s.anchor.width), f64::from(s.anchor.height));
                let v = gridcraft_engine::model::corner_radius(s.format.corner, w, h);
                let lang = crate::i18n::current(p.ctx());
                let tr = |t: &str| lang.tr(t).to_string();
                let text = krub_icons::shape_pane::corner_readout_text(&tr, &crate::ribbon::corner_number(app, v));
                krub_icons::shape_pane::paint_corner_readout(p, at, text);
            }
        }
    }
    Some((start, r))
}

/// The selected object's turn in degrees (a shape's `format.rotation`), and whether its frame
/// shows a rotation handle and resize handles (an ink stroke shows neither).
pub fn frame_of(sh: &Sheet, o: ObjRef) -> (f32, bool, bool) {
    // A locked object has no handles (owner, 2026-11-23).
    let locked = sh.object_anchor(o).is_some_and(|a| a.locked);
    let (deg, rotates, resizes) = match sh.shapes.iter().find(|s| o.kind == ObjKind::Shape && s.id == o.id) {
        Some(s) => {
            let deg = if s.format.rotation.is_finite() { s.format.rotation.rem_euclid(360.0) } else { 0.0 };
            (deg, s.kind != ShapeKind::Ink, s.kind != ShapeKind::Ink)
        }
        None => (0.0, false, true),
    };
    (deg, rotates && !locked, resizes && !locked)
}

/// How far from a corner of a selected chart's values outline a press still grabs it.
const DATA_HANDLE_REACH: f32 = 6.0;
/// The corners of a values outline, which drag it (#4389).
const DATA_HANDLES: [crate::objects::Handle; 4] =
    [crate::objects::Handle::TopLeft, crate::objects::Handle::TopRight, crate::objects::Handle::BottomLeft, crate::objects::Handle::BottomRight];

/// The selected chart and its data as blocks on sheet `si` (`sh`), while the chart lies on screen
/// within `clip`: the blocks a drag of its values outline previews, else where they are. `None`
/// when no chart is selected, its data is on another sheet or its series are not one block.
pub(crate) fn selected_chart_data(
    app: &SheetApp,
    geo: &Geo,
    wb: &Workbook,
    si: usize,
    sh: &Sheet,
    clip: Rect,
) -> Option<(u32, gridcraft_engine::chart_data::ChartData)> {
    if objects_hidden(wb) {
        return None;
    }
    let id = app.selected_chart()?;
    let ch = sh.charts.iter().find(|ch| ch.id == id)?;
    let dragged = match app.grid.drag {
        crate::grid::Drag::ChartData { chart, to, .. } if chart == id => Some(to),
        _ => None,
    };
    // A drag that scrolls the chart away keeps its preview: the block is still being dragged.
    if dragged.is_none() && !anchor_rect(geo, sh, &ch.anchor).intersects(clip) {
        return None;
    }
    let data = gridcraft_engine::chart_data::chart_data(wb, si, ch).filter(|d| d.sheet == si)?;
    Some((id, dragged.flatten().map_or(data, |to| data.moved(to))))
}

/// Where the handle on corner `h` of the values outline `rr` is painted.
fn data_handle_rect(h: crate::objects::Handle, rr: Rect) -> Rect {
    Rect::from_center_size(h.pos(rr), vec2(7.0, 7.0))
}

/// Outlines a chart's data as Excel does: series names in red, category labels in purple and
/// values in blue (#4390), with a handle on each corner of the values (#4389). Each pane clips
/// its own part, so frozen panes show the block once.
fn paint_chart_data(p: &Painter, geo: &Geo, sh: &Sheet, data: &gridcraft_engine::chart_data::ChartData) {
    let t = Tokens::get(p.ctx());
    let blocks = [(data.names, 1, false), (data.categories, 2, false), (Some(data.values), 0, true)];
    for (range, color, handles) in blocks.into_iter().filter_map(|(r, c, h)| r.map(|r| (r, t.ref_color(c, true), h))) {
        let rr = geo.range_rect(sh, range);
        for pane in geo.range_panes(range) {
            let pp = p.with_clip_rect(pane.intersect(p.clip_rect()));
            pp.rect_stroke(rr, 0.0, Stroke::new(1.5, color), StrokeKind::Inside);
            if handles {
                for h in DATA_HANDLES {
                    pp.rect_filled(data_handle_rect(h, rr), 0.0, Color32::WHITE);
                    pp.rect_filled(data_handle_rect(h, rr).shrink(1.0), 0.0, color);
                }
            }
        }
    }
}

/// The corner of the selected chart's values outline under `p`, with the chart and its values
/// block. Like [`hit`], only over the cell area and while objects show; the caller asks
/// [`hit`] first, since objects paint over the outline.
pub fn chart_data_handle(app: &SheetApp, geo: &Geo, sh: &Sheet, p: Pos2) -> Option<(u32, gridcraft_engine::core::RangeRef, crate::objects::Handle)> {
    if !geo.cells.contains(p) {
        return None;
    }
    let wb = &app.session.active()?.wb;
    let (id, data) = selected_chart_data(app, geo, wb, wb.active_sheet(), sh, geo.cells)?;
    let rr = geo.range_rect(sh, data.values);
    // Only a corner some pane paints: with frozen panes, a corner scrolled under the frozen band
    // is hidden, and the frozen cells it lies under keep the press.
    let panes = geo.range_panes(data.values);
    DATA_HANDLES
        .into_iter()
        .filter(|h| panes.iter().any(|pane| pane.intersects(data_handle_rect(*h, rr))))
        .map(|h| (h, h.pos(rr).distance(p)))
        .filter(|(_, d)| *d <= DATA_HANDLE_REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(h, _)| (id, data.values, h))
}

/// Where object `o` sits on the sheet (logical coordinates), when it exists on `sh`.
pub fn object_rect(geo: &Geo, sh: &Sheet, o: ObjRef) -> Option<Rect> {
    sh.object_anchor(o).map(|a| anchor_rect(geo, sh, &a))
}

/// The resize handle of the selected object under `p`, with the object and its rect. Handles
/// reach a little outside their object, so they win over [`hit`], but like it only over the cell
/// area: a handle that lies under the headers, the formula bar or a scroll bar leaves the press
/// to them. Nothing while objects are hidden.
pub fn selected_handle(app: &SheetApp, geo: &Geo, sh: &Sheet, p: Pos2) -> Option<(ObjRef, Rect, crate::objects::Handle)> {
    if !geo.cells.contains(p) || app.session.active().is_some_and(|d| objects_hidden(&d.wb)) {
        return None;
    }
    let o = app.selected_object?;
    let r = object_rect(geo, sh, o)?;
    let (deg, _, resizes) = frame_of(sh, o);
    if !resizes {
        return None;
    }
    crate::objects::handle_at(r, crate::frame::turn(p, r.center(), -deg)).map(|h| (o, r, h))
}

/// The selected shape and its rect when `p` is on its rotation handle.
pub fn selected_rotate(app: &SheetApp, geo: &Geo, sh: &Sheet, p: Pos2) -> Option<(ObjRef, Rect)> {
    if !geo.cells.contains(p) || app.session.active().is_some_and(|d| objects_hidden(&d.wb)) {
        return None;
    }
    let o = app.selected_object?;
    let r = object_rect(geo, sh, o)?;
    let (deg, rotates, _) = frame_of(sh, o);
    (rotates && matches!(crate::frame::grab_at(r, deg, true, p), Some(crate::frame::Grab::Rotate))).then_some((o, r))
}

/// The selected rounded rectangle and its rect when `p` is on its corner handle.
pub fn selected_corner(app: &SheetApp, geo: &Geo, sh: &Sheet, p: Pos2) -> Option<(ObjRef, Rect)> {
    if !geo.cells.contains(p) || app.session.active().is_some_and(|d| objects_hidden(&d.wb)) {
        return None;
    }
    let o = app.selected_object?;
    let r = object_rect(geo, sh, o)?;
    let (deg, _, resizes) = frame_of(sh, o);
    let at = corner_handle_of(sh, o, r, deg).filter(|_| resizes)?;
    crate::frame::corner_handle_wins(r, deg, at, p).then_some((o, r))
}

/// Where the corner handle of `o` is on screen when it is a rounded rectangle (frame `r` turned
/// `deg`).
fn corner_handle_of(sh: &Sheet, o: ObjRef, r: Rect, deg: f32) -> Option<Pos2> {
    let s = sh.shapes.iter().find(|s| o.kind == ObjKind::Shape && s.id == o.id && s.kind == ShapeKind::RoundedRectangle)?;
    Some(crate::frame::corner_handle(r, deg, corner_px(&s.format, r)))
}

/// The topmost object under `p` and its rect: form controls paint on top, so they are hit first,
/// then slicers, charts, pictures and shapes (equations included), each from the top of its stack.
/// Nothing is hit outside the cell area or while objects are hidden.
pub fn hit(app: &SheetApp, geo: &Geo, sh: &Sheet, p: Pos2) -> Option<(ObjRef, Rect)> {
    if !geo.cells.contains(p) || app.session.active().is_some_and(|d| objects_hidden(&d.wb)) {
        return None;
    }
    for c in sh.controls.iter().rev() {
        let r = anchor_rect(geo, sh, &c.anchor);
        if r.contains(p) {
            return Some((ObjRef::new(ObjKind::Control, c.id), r));
        }
    }
    // The topmost object first (the sheet's stacking order, reversed).
    for (o, at) in sh.stacking_indexed().into_iter().rev() {
        let found = match o.kind {
            ObjKind::Slicer => sh.slicers.get(at).map(|x| anchor_rect(geo, sh, &x.anchor)).filter(|r| r.contains(p)),
            ObjKind::Chart => sh.charts.get(at).map(|x| anchor_rect(geo, sh, &x.anchor)).filter(|r| r.expand(4.0).contains(p)),
            ObjKind::Image => sh.images.get(at).map(|x| anchor_rect(geo, sh, &x.anchor)).filter(|r| r.contains(p)),
            ObjKind::Shape | ObjKind::Equation => sh.shapes.get(at).and_then(|s| {
                let r = anchor_rect(geo, sh, &s.anchor);
                let deg = if s.format.rotation.is_finite() { s.format.rotation } else { 0.0 };
                r.expand(3.0).contains(crate::frame::turn(p, r.center(), -deg)).then_some(r)
            }),
            ObjKind::Control => None,
        };
        if let Some(r) = found {
            return Some((o, r));
        }
    }
    None
}

/// The colour ink is painted in: a highlighter (a stroke over 8 pt wide) is translucent, by its
/// width in points, so the live pen stroke and the committed ink agree at every zoom.
pub(crate) fn ink_color(line: Color32, width_pt: f32) -> Color32 {
    if width_pt > 8.0 { line.gamma_multiply(0.45) } else { line }
}

/// Dash and gap lengths for an outline `width` wide.
/// A shape's effects: its outer shadow and glow (painted before the shape, which covers their inner
/// part), and its fill faded towards the edge when it has soft edges (`soft`).
#[allow(clippy::too_many_arguments)]
fn paint_effects(
    p: &Painter,
    wb: &Workbook,
    sp: &gridcraft_engine::model::Shape,
    r: Rect,
    z: f32,
    base_fill: Color32,
    lw: f32,
    soft: bool,
    place: &dyn Fn(Pos2) -> Pos2,
) {
    let f = &sp.format;
    let alpha = |c: Color32, t: f32| c.gamma_multiply((1.0 - t / 100.0).clamp(0.0, 1.0));
    if let Some((pts, closed)) = effect_path(sp.kind, r, corner_px(&sp.format, r)) {
        let px = |pt: f32| pt * 96.0 / 72.0 * z;
        let placed: Vec<Pos2> = pts.iter().map(|q| place(*q)).collect();
        let solid = closed && base_fill != Color32::TRANSPARENT;
        let width = if closed { 0.0 } else { f.line_width.map_or(2.0, |_| lw) };
        if let Some(sh) = f.shadow {
            let a = sh.dir.to_radians();
            let off = vec2(a.cos(), a.sin()) * px(sh.dist);
            let moved: Vec<Pos2> = placed.iter().map(|q| *q + off).collect();
            let black = Color32::BLACK.gamma_multiply((1.0 - sh.transparency / 100.0).clamp(0.0, 1.0));
            paint_halo(p, &moved, closed, solid, width, px(sh.blur), black);
        }
        if f.glow_radius > 0.0 {
            let c = match f.glow_color {
                gridcraft_engine::model::Color::Auto => gridcraft_engine::model::Color::Theme(4, 0),
                c => c,
            };
            let c = alpha(c.resolve(&wb.theme).map(theme::color32).unwrap_or(Color32::GOLD), f.glow_transparency);
            paint_halo(p, &placed, closed, false, width, px(f.glow_radius) * 2.0, c);
        }
        if soft && closed {
            // The fill at full strength inside the soft band, fading to nothing at the edge.
            let (hw, hh) = (r.width() / 2.0, r.height() / 2.0);
            let edge = px(f.soft_edge).min(hw).min(hh);
            let (sx, sy) = (((hw - edge) / hw.max(0.01)).max(0.0), ((hh - edge) / hh.max(0.01)).max(0.0));
            let inner: Vec<Pos2> = pts.iter().map(|q| place(r.center() + vec2((q.x - r.center().x) * sx, (q.y - r.center().y) * sy))).collect();
            p.add(soft_fill_mesh(&placed, &inner, place(r.center()), base_fill));
        }
    }
}

/// A standard shape (owner, 2026-11-19): the shared library's outlines in `r`, moved by `place`
/// (flips and rotation), filled with `fill` (concave ones too) and outlined by `outline`.
fn paint_preset(
    p: &Painter,
    id: gridcraft_engine::model::PresetId,
    r: Rect,
    fill: Color32,
    place: &dyn Fn(Pos2) -> Pos2,
    outline: &dyn Fn(&Painter, &[Pos2], bool),
) {
    let Some(g) = id.geometry(f64::from(r.width()), f64::from(r.height())) else { return };
    for part in &g.paths {
        for (pts, closed) in krub_icons::shape_gallery::polylines(&part.path) {
            let pts: Vec<Pos2> = pts.into_iter().map(|q| place(pos2(r.left() + q.x as f32, r.top() + q.y as f32))).collect();
            let filled = part.fill != craft_drawingml::preset::FillMode::None;
            if filled && closed && fill != Color32::TRANSPARENT && (3..=4000).contains(&pts.len()) {
                p.add(egui::Shape::mesh(krub_icons::shape_gallery::fill_mesh(&pts, fill)));
            }
            if part.stroke {
                outline(p, &pts, closed);
            }
        }
    }
}

/// The outline of a shape the effects follow, before rotation and flips: its points and whether
/// it is closed (a line is not). `None` for kinds without effects (ink, icons, equations).
fn effect_path(kind: ShapeKind, r: Rect, corner: f32) -> Option<(Vec<Pos2>, bool)> {
    Some(match kind {
        ShapeKind::Rectangle | ShapeKind::TextBox => (vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], true),
        ShapeKind::RoundedRectangle => (rounded_rect_points(r, corner), true),
        ShapeKind::Ellipse => (
            (0..64)
                .map(|i| {
                    let a = i as f32 / 64.0 * std::f32::consts::TAU;
                    pos2(r.center().x + r.width() / 2.0 * a.cos(), r.center().y + r.height() / 2.0 * a.sin())
                })
                .collect(),
            true,
        ),
        ShapeKind::Triangle => (vec![pos2(r.center().x, r.top()), r.right_bottom(), r.left_bottom()], true),
        ShapeKind::Line | ShapeKind::Arrow => (vec![r.left_top(), r.right_bottom()], false),
        ShapeKind::Preset(id) => {
            let g = id.geometry(f64::from(r.width()), f64::from(r.height()))?;
            let first = g.paths.iter().find(|p| p.fill != craft_drawingml::preset::FillMode::None)?;
            let (pts, closed) = krub_icons::shape_gallery::polylines(&first.path).into_iter().next()?;
            (pts.into_iter().map(|q| pos2(r.left() + q.x as f32, r.top() + q.y as f32)).collect(), closed)
        }
        _ => return None,
    })
}

/// A convex fill with soft edges: `color` over the `inner` outline (a fan from `center`), then a
/// band out to the `outer` outline (point for point) whose colour fades to transparent.
fn soft_fill_mesh(outer: &[Pos2], inner: &[Pos2], center: Pos2, color: Color32) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    let n = outer.len().min(inner.len());
    if n < 3 {
        return mesh;
    }
    let n32 = n as u32;
    // 0: the centre; 1..=n: the inner outline; n+1..=2n: the outer one.
    mesh.colored_vertex(center, color);
    for q in &inner[..n] {
        mesh.colored_vertex(*q, color);
    }
    for q in &outer[..n] {
        mesh.colored_vertex(*q, Color32::TRANSPARENT);
    }
    for i in 0..n32 {
        let j = (i + 1) % n32;
        mesh.add_triangle(0, 1 + i, 1 + j);
        mesh.add_triangle(1 + i, 1 + n32 + i, 1 + n32 + j);
        mesh.add_triangle(1 + i, 1 + n32 + j, 1 + j);
    }
    mesh
}

/// A soft halo along `pts` (a shadow or a glow): the shape itself when `solid`, then strokes
/// widening to `spread` pixels whose colour fades out. `width` is an open path's own width.
fn paint_halo(p: &Painter, pts: &[Pos2], closed: bool, solid: bool, width: f32, spread: f32, color: Color32) {
    if pts.len() < 2 || color.a() == 0 {
        return;
    }
    let mut path = pts.to_vec();
    if closed {
        path.push(pts[0]);
    }
    if solid {
        p.add(PathShape::convex_polygon(pts.to_vec(), color.gamma_multiply(0.6), Stroke::NONE));
    }
    const N: usize = 6;
    for k in (1..=N).rev() {
        let w = width + spread * k as f32 / N as f32;
        p.add(PathShape::line(path.clone(), PathStroke::new(w.max(1.0), color.gamma_multiply(0.6 / N as f32))));
    }
    if !solid && !closed {
        p.add(PathShape::line(path, PathStroke::new(width.max(1.0), color.gamma_multiply(0.6))));
    }
}

fn dash_pattern(d: gridcraft_engine::model::LineDash, width: f32) -> (f32, f32) {
    use gridcraft_engine::model::LineDash as D;
    match d {
        D::Dot | D::SysDot => (width, width * 2.0),
        D::LgDash | D::LgDashDot | D::LgDashDotDot => (width * 8.0, width * 3.0),
        D::DashDot | D::SysDashDot | D::SysDashDotDot => (width * 4.0, width * 2.0),
        _ => (width * 4.0, width * 3.0),
    }
}

/// A rounded rectangle's outline as points (for drawing it turned or with a dashed outline).
/// A rounded rectangle's corner radius on screen, for its frame `r` on screen: its own corner (a
/// share of the shorter side), else the default.
pub(crate) fn corner_px(f: &gridcraft_engine::model::ShapeFormat, r: Rect) -> f32 {
    gridcraft_engine::model::corner_radius(f.corner, f64::from(r.width()), f64::from(r.height())) as f32
}

fn rounded_rect_points(r: Rect, radius: f32) -> Vec<Pos2> {
    let k = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let corners = [
        (r.right() - k, r.top() + k, -90.0_f32),
        (r.right() - k, r.bottom() - k, 0.0),
        (r.left() + k, r.bottom() - k, 90.0),
        (r.left() + k, r.top() + k, 180.0),
    ];
    let mut pts = Vec::with_capacity(36);
    for (cx, cy, start) in corners {
        for i in 0..=8 {
            let a = (start + i as f32 * 90.0 / 8.0).to_radians();
            pts.push(pos2(cx + k * a.cos(), cy + k * a.sin()));
        }
    }
    pts
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;

    use gridcraft_chart::Measure;

    use super::*;

    /// Soft edges fade an opaque fill too: the edge is transparent, the inside keeps the colour
    /// (the earlier stacked layers came out solid for an opaque fill, seen in the browser 2026-11-16).
    #[test]
    fn soft_edges_fade_an_opaque_fill_to_the_edge() {
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 60.0));
        let outer = vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
        let inner: Vec<Pos2> = outer.iter().map(|q| r.center() + (*q - r.center()) * 0.8).collect();
        let blue = Color32::from_rgb(20, 80, 120);
        let mesh = soft_fill_mesh(&outer, &inner, r.center(), blue);
        assert_eq!(mesh.vertices.len(), 9);
        assert_eq!(mesh.indices.len(), 4 * 9);
        assert!(mesh.vertices[1..5].iter().all(|v| v.color == blue), "the inside is the fill");
        assert!(mesh.vertices[5..].iter().all(|v| v.color == Color32::TRANSPARENT), "the edge has faded out");
        assert!(soft_fill_mesh(&outer[..2], &inner[..2], r.center(), blue).is_empty());
    }

    thread_local! {
        /// Charts resolved and rendered on this thread (a test runs on its own thread).
        pub(crate) static RENDERS: Cell<usize> = const { Cell::new(0) };
    }

    /// The production measure is not monotone for labels with a line break: egui lays the text out
    /// line by line, so ending a prefix with `\n…` can be narrower than the shorter `iii…`. The
    /// chart's label fitting must not assume otherwise (#1152).
    #[test]
    fn egui_measure_shrinks_when_a_prefix_ends_in_a_line_break() {
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::pinned_font_definitions());
        let mut checked = false;
        // Fonts are ready from the second pass on.
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let m = EguiMeasure { painter: ui.painter(), z: 1.0 };
                let (short, long) = (m.text_width("iii…", 11.0, false), m.text_width("iiii\n…", 11.0, false));
                checked = long < short;
            });
            out.textures_delta.clear();
        }
        assert!(checked);
    }
}
